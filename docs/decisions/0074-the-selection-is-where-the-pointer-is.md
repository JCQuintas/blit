# 0074: The selection is where the pointer is

Status: accepted (2026-12-26). Asked for: "when hovering something with a mouse, the
selection state should change to the mouse hovered one, not the keyboard/controller one."

A row was lit where the keys were on it, and lit the same under the pointer: two lit rows
in one list, and nothing to say which of them `enter` would pick. A card had the white line
where the keys were and a grey one under the pointer.

## What the programs people know do

Programs made for a television that also take a pointer move the selection to what the
pointer is over: Kodi does, and Steam's Big Picture. One thing is lit, and the keys go on
from there. A page in a browser keeps the two apart, which is right for a form, where the
selection says where typing goes.

## Decision

- **The pointer coming over something that the keys can be on puts the selection there.**
  A card of the grid, a row of the list under the face and of every list it leads to, an
  answer to a question, a row of the player's lists, a row of Settings, a row of Blit's
  list of files. The keys and a controller go on from where the pointer left it.
- **Nothing is brought into view for it.** The keys bring what they select into view; the
  pointer is over what it selects already, and a list that moved under it would put
  something else there.
- **A pointer lying still takes nothing back.** GPUI lets nothing be under the pointer
  after a key until the pointer moves again, and a controller's buttons come to the window
  as keys (`pad::press`): the selection moved by either stays where it was put, whatever
  the pointer rests over. With the wheel the selection goes with what comes under the
  pointer, as it does in those programs.
- **Home's top says the card the pointer is on,** as it says the one the keys are on: it
  is the selection it follows. The server is asked for the rest of what it says only once
  the selection rested, as before.
- **Not where the selection says where typing goes.** On the form to sign in the faces
  and the servers are picked by a click; the pointer over one takes the keys out of no
  field. A search keeps the keys in its field while the pointer is over a card. The board
  of keys for a controller stays as it was: the pointer over a key does not move it.
- **Not the names along a top.** The libraries in the bar and the sections of Settings are
  gone to by a click: the selection being on one shows it, and a pointer passing over
  must not.

## Tried

- `cargo test`: in the player's list the selection goes to the row the pointer comes
  over, a controller goes on from there, and the pointer lying where it was does not take
  it back until it moves (`the_selection_in_a_list_is_where_the_pointer_is`).
- The page in a browser without a window, signed in to the test server: the pointer over
  a card of home gave it the line and put it at home's top, and a key went on from it; the
  same in the list under the face, and in Settings, with one row lit each time. In the
  library of 120, the wheel turned under a pointer lying still (an event made up in the
  page): the line went to the card that came under the pointer, and a key went on from
  that one.
- Not tried: the programs in a window of their own; Blit's list of files under a pointer;
  a wheel that somebody turns.

## Not a finger (2026-12-27)

A finger that draws a screen along is over one thing after another, as a pointer is, and
so the selection went wherever it passed. 0087: under a finger nothing is selected, and
every `on_hover` here asks `parts::selecting(window)` first.
