# 0089: On a phone: every size step, a browser's own back, episodes downward, and waiting said

Status: accepted, 2026-12-28. Tried in a browser without a window: as a phone (412 by
915 and 360 by 740 points, touched), as a narrow window with keys (500 by 480), and the
form against a stand-in that takes a connection and never answers. Not in the emulator,
not on a device, not in the iPhone app, and a browser's own button not at all: see
"Known to be missing".

## Context

Of what 0088 left for the owner to ask for, the owner asked: "why is size of everything
not working? make it work. 1. fix the browser back and 3 go ahead", the third being the
episodes downward; and said of the phone that had seemed stuck at a code (0088 had no
answer for it): "the real android phone issue was just long timeout without a proper
"loading/waiting" visual".

## Decision

- **"Size of everything" does something in a narrow window.** Why it did not: a step
  counted for no more than the window's width over 640 (0058), and a phone held upright
  is narrower than that, so every step was drawn once. That floor is the size the wide
  layout needs, and a narrow window has a layout of its own (0086), which was looked at
  down to 300 points wide and holds. So under 640 wide the six steps are spread evenly
  from 1 to the window's width over 300, and to no more than 1.5 (`size::scale`): on a
  phone 412 wide the last step is 1.37 times, on one 360 wide 1.2 times, and at 300 and
  under there is one size. By the width alone: the keys a phone brings up take height,
  and what is drawn must not jump as they come.
- **A browser's own way back goes back in Blitfin.** The page is one address from its
  first screen to its last, so the browser's button, and a phone's edge, left it from
  anywhere. Now the page puts a place into the browser's history for each step in from
  the first screen (`platform::back::deep`, asked as the top view is drawn): a level of
  the grid, a list that is open, Settings and a list open there, the player, a code at
  the form. When the browser goes back one of them, the key that goes back is pressed
  for it (`platform::back::hear`): until the program is no deeper than the place come
  to, eight times at most and a moment apart, since a press may only put away what no
  step was counted for (a panel of the player's, the keys on the bar, the whole screen
  the player had, which it hears about from the browser a moment later). When the
  program goes back by itself, the history is taken back as far. Forward leads nowhere: the history
  is put back to where the program is. A page loaded anew starts at its first screen
  and takes the history back to it.
  A place for each step and not one place put back after each going back: Chrome
  leaves out, when its button is pressed, places a page made without having been
  touched since the last going back, and a place put back from inside that going back
  is one.
  Nothing of this in the apps, which have the device's way back as the key already
  (0080, 0083), nor in the programs with a window of their own.
- **A season's episodes are a list downward in a narrow window**, and so is whatever a
  narrow grid has of wide pictures, a playlist's items: a row to each, its picture 128
  points wide at the left, beside it its name, a quiet line (how long it is, then what
  a card says under its name) and two lines of what it is about. A row that goes
  sideways showed two and a third of them and their names alone; two across, as 0088
  had a playlist, left no room for words. A touch plays, as before (0070). The keys and
  a controller go down it a row at a time, the page going with them, and it has no
  left and no right.
- **What is waited for is said.** Asking for a code showed nothing but a quiet button
  far above until the server answered, for as long as fifteen seconds. Now the code's
  screen is there at once: its boxes empty, the mark building itself, "Asking the
  server for a code.", and "Give up", which ends the asking. With the code it says
  "Waiting to be let in." The form's own button has the mark beside "Signing in…".
  The fifteen seconds stay.
- Words held to a number of lines end in the sign for more where they are cut. They
  were cut bare, which the bigger steps showed at home.
- The key that is none, which the player types to put the pointer away, brings no
  selection under a finger (0088 took it for a key).

## Not taken

- **The browser's forward** opening again what was gone back from. It would take the
  program to know how to get to any of its places from an address.
- **An address for each place.** The address stays the one the page was come by, with
  what it said (`?item=`).
- **A shorter wait** for a server that does not answer.

## Known to be missing

- A browser's own button was never pressed: a browser without a window has none. What
  was tried is the page's own `history.back()`, which Chrome does not hold to its rule
  about places made untouched. What opens by itself (what an address asked to be
  played, what a group plays) makes its place untouched, and Chrome's button may then
  leave the page from there. `docs/qa-checklist.md` has it to try by hand.
- A press for a panel of the player's is not counted, so going back from the player
  with a panel open leaves the player at once.
- Not tried in the apps: the page is the same, and they answer back themselves.

## How it was checked

`cargo test`: the steps in a narrow window (`every_step_does_something_in_a_narrow_window`),
the keys' way through a list among rows (`a_list_among_rows_is_gone_through_card_by_card`),
the columns (`as_many_cards_as_fit_and_never_none`), the form
(`a_code_takes_the_address_alone_and_can_be_given_up`). In the page, without a window:
home, a film's page, the libraries' list and a library at steps 3 and 5; a season's page
and a playlist touched, and a season's list gone down and up with the keys in a window
480 high; the history's depth read after each of: into a film's page and back, a list
open and back, two levels in and the program's own back, the player and back, a code
asked for and back, the player with the whole screen and back.
