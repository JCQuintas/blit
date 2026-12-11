# 0051: What the keys are on has to show

Status: accepted (2026-12-11). Plan §6.5: "Full keyboard navigation and shortcuts; focus
rings visible". The screens were read for it, one by one: wherever keys or a controller
move something or pick something, is the thing they are on marked, and marked apart from
where the pointer happens to be?

## What was found

Marked already, and left as it was: the cards of every grid and row (a blue border, the
name brighter), the search box, the board of keys for a controller, the form's fields and
what it offers.

Not marked well enough, and mended:

| Where | What was wrong | Now |
|---|---|---|
| the player's lists (audio, subtitles, quality) | the row the keys are on and the row under the pointer had the same shade: with the pointer resting on one row, nothing said which row enter would take | the keys' row has a ring as well; the pointer's only the shade. The check still says what is on |
| Blitfin's lists (genre, year, letter, things to do) | the same, and the shade was faint | the same ring |
| the form, on something it offers | no field was marked, yet what is typed goes to one | that field keeps its caret; the ring is the offer's, where enter goes |
| the form's button | looked the one enter presses also while enter would take an offer | dimmer then |
| the card of what is next, the card for skipping | said the keys (`n`, `esc`, `enter`) to somebody holding a controller | say the controller's buttons once one has been used, as its own kind prints them (`pad::press_name`) |

## Decision

- **A ring is for the keys, a shade for the pointer.** Both can be on screen at once, on
  different things, and enter takes the ringed one.
- **What has a key of its own gets no ring**: the buttons of the control bar, the way
  back, the buttons of a grid's heading. Nothing moves among them; each is pressed by its
  key or button, and the controller's line says which. They change under the pointer only.
- **A card that names what to press names what is being pressed**: the keyboard's key, or
  the controller's button once a controller has been used in the run.

## Verification

2026-12-11. Tests of the window, of the form and of the grid pass as before; one now also
asks that a card names `enter` until a controller is used and `A` after. Format, lint for
both targets and the tests pass.

Seen in pictures on Linux (`docs/linux-runs.md`; the Mac's screen was locked):

| Picture | Seen |
|---|---|
| a movie, the subtitles list, the keys on its first row, the pointer on its last | a ring and the shade on the first, the shade alone on the last, the check on the one between |
| home, the list of things to do, by controller | a ring on its first row |
| the form as it opens for somebody who signed in before | the ring on who is offered, the caret in the empty password field without one, the button dim |
| from home, what is next up, near its end, after a controller's press | "Play now (RB)", "Stop after this (B)" |

## Not done, not verified

- The card for skipping was not seen in a picture with a controller's name on it; the
  test covers the naming, and the card of what is next shows it.
- The button that opened a list does not look pressed while the list is open.
- In a search with the board of keys open, the selected card keeps its blue border while
  the keys are the board's. The board's key is filled as well, which tells them apart; a
  person should say whether that is enough.
- Stepping along the seek bar by key or controller shows no time and no picture above it:
  those follow the pointer only.
- "Or with a code" on the form is a shortcut and looks like a link, not like something
  the keys can be on.
- Colours were not measured for contrast.
