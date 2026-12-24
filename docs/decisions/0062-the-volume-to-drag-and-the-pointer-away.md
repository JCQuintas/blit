# 0062: The volume to drag and to keep, and the pointer out of the way

Status: accepted (2026-12-24). Asked for as "ui is still crap, we need to ensure all patterns
are correct, eg: user input needs the correct pointer, ui is missing necessary parts of a
player, eg volume". Every screen was gone through for what somebody with a pointer, keys or a
controller is used to finding and did not find. That is more than one change holds. This is
the first: the player's sound and its pointer. The rest is under "Left".

## Decision

- **The volume is a line to drag**, beside the button that turns the sound off, drawn as the
  seek bar is (`seek_bar::line`). The sound follows at once while it is dragged, unlike a
  seek, which waits to be let go: a volume is found by ear. A drag that leaves the line goes
  on. The percentage that stood there is gone: the line says it.
- **A wheel turns it**, over the picture and over the bar: a notch a step, a twentieth as
  with the keys, and on a trackpad 24 points of stroke a step. Pushed away is louder. macOS
  turns a wheel around so that what scrolls follows the fingers, says whether it does
  (`com.apple.swipescrolldirection`), and is turned back (`app::wheel`): the volume is
  nothing that scrolls. Not while a list is open, which scrolls by itself.
- **Turning it up is sound on.** With the sound off, the key, the wheel or a press on the
  line turn it on: whoever does that wants to hear it. Turning it down leaves it off: that is
  somebody making sure before the sound comes back. With the sound off the line is empty.
- **From nothing, the button goes back** to the last volume that was above nothing, and for
  a drag to where the drag began, not to the last little the drag went through.
- **What plays next is as loud**, and as silent: `app::sound`, picked wherever a player
  changes it, by whoever (the keys, a controller, the system's media keys, a remote).
- **The volume is kept between runs**, as `k-sound` among the settings, in hundredths
  (`blitfin.sound` in a page). Not whether the sound was off: a program that starts silent
  looks broken. Written one after the other and only the last of several: a drag picks
  many in a moment.
- **Blit keeps it too**, the first thing it keeps (ADR 0007 and 0016 said "nothing yet"):
  under `BLIT_CONFIG_DIR`, or where the system has such things, which
  `platform::storage::settings_dir` says for both programs now. A scripted run neither
  takes it nor keeps it: it plays at full volume as it always did, and says `volume=`.
- **The pointer is a hand** over the seek bar and the volume's line, as over the buttons:
  they take a press.
- **The controls stay under a pointer that rests on them.** They went after three seconds
  whatever the pointer was on, from under it too. Leaving the bar counts as a move.
- **The pointer goes with the controls**, where it is on the picture, until it moves
  (ADR 0018 left it lying there). GPUI has no call for that at this pin. It hides the
  pointer by itself when something is typed, on every system it runs on: so something is
  typed that is nothing (`pad::pointer_away`), and nobody is told it was a key. A screen
  with a field to type into must not do this: nothing typed would replace what is selected.

## Checked

- Tests in `crates/app`: the volume follows a drag at once, a drag that leaves the line goes
  on, nothing of it reaches the picture, and from nothing the button goes back to where the
  drag began; turning up is sound on and turning down is not; a wheel turns a step a notch
  over the picture and over the bar, half a step of trackpad waits for the other half, and a
  wheel does nothing with a list open; what plays next is as loud as what played last; a
  scripted run takes no volume and picks none; the key that is nothing does nothing, wakes
  nothing and is no key to the legend; what is picked many times in a moment is kept once,
  without whether the sound was off, and the next run takes it.
- Scripted runs of Blit on macOS, 960 by 540: the line at 70 % with its knob after six times
  `down`, and empty beside a crossed-out loudspeaker after `m`.

## Left

- **Nobody has seen the pointer go, or the bar stay.** A scripted run has no pointer of the
  system's, and keeps its controls up for its picture. `docs/qa-checklist.md` has both, and
  the wheel on a Mac with natural scrolling on and off.
- A desktop other than macOS that turns the wheel around turns the volume around: GPUI's
  scroll event does not say whether it was turned (Wayland could: `axis_relative_direction`).
- On Windows nothing says that the pointer left the window from the bar; the window says
  that it left, and the bar then goes at once and not after three seconds. Not run there.
- A window narrower than 560 points has neither the button nor the line: the keys and the
  wheel only, and nothing says how loud.
- Still to come from the same look through the screens:
  - The player: how fast it plays, buttons to step back and forward, playing again at the
    end, something that turns while it loads, trying again after a problem, a long title
    cut short, what a key just did said on the picture.
  - Text: a field with a caret that moves, a selection, the clipboard, an input method, the
    pointer of a text field, a way to see a password; for the form to sign in and for
    search, which take typed letters one by one today.
  - Browsing: what a button looks like pressed and while it works, bars that show how far a
    list is scrolled, a mouse's button to go back, the smallest size of a window.
