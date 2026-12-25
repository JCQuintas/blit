# 0057: What every screen offers the pointer, the keys and a controller

Status: accepted (2026-12-17). A pass over every screen of both programs, after a review of
them from pictures and from the source (ten heuristics of use, 24 of 40 before it; what it
found is in the table further down), and a second review of the result by a reader who had
not seen the first (25 of 40; the last section). It changes how screens say what can be done on them,
and where a pointer can do it. It changes no look: the colours, the font and the shapes
are the ones there were.

ADR 0067 changed when the line of keys shows: to somebody at a controller, and at the keys only when asked (`?`).

## Decision

- **Colours go by name.** `crates/app/src/theme.rs` has them, and no screen writes one out.
  A text field's edge and a key's cap take a new one, `LINE_STRONG`, four times as bright
  as the ground: the edge there was stood out from it by less than two, too little to
  find a field by.
- **One line along the bottom says what the keys do** (`crates/app/src/legend.rs`), each
  key in a cap, at home, in a library, on a page, in a list and in Blit's list of files.
  Once a controller is used it says the same of its buttons, in that controller's words
  (ADR 0035), and a key pressed on a keyboard turns it back: `pad::key_pressed` hears every
  keystroke and tells a controller's, which are sent as keystrokes too, from a key's.
- **Whatever a key does, something on the screen does for a pointer:**
  - "Search" and "More" at the end of the top line. "More" opens the list that only a
    controller's start button opened, and `m` does now. "Switch user" and "Sign out" are
    in it, and no longer in the top line.
  - a page about an item has buttons for what its keys do: "Resume from 1:30" or "Play" or
    "Open", "Play from the start", "Mark watched", "Add to favourites". Each shows its key,
    or its button.
  - a library's choices (letter, genre, year, which to show, the order) are bordered words
    that each say what is chosen and open a list of it. The order and which to show had no
    list, only a key that stepped through them (`o`, `u`: those still do). Under 900
    points of width they give way, and "More" has them all.
  - "Try again" where a level would not load; "Give up" while a code waits to be let in
    (ADR 0038); "Go to home" where what the command line asked for was not found, which
    was a screen with no way on; the arrow up a folder in Blit's list (ADR 0053).
  - the keys of the on-screen keyboard take a click.
- **A list says what it is of** in a line over its rows, in the player too, and a click
  beside an open list closes it and does nothing else. It opened the card under it.
- **Signing out asks first**, in a list whose first row is "Stay signed in": coming back
  takes the password. `ctrl-shift-o` therefore wants `down enter` after it. Switching
  users does not ask: nothing is lost by it (ADR 0040).
- **What went wrong signing in is said in plain words under the field it is about**, and
  the keys go to that field: "No server answered at …", "An address starts with http:// or
  https://", "The server did not take this name and password". The password is still
  emptied (ADR 0028). An empty address field shows what an address looks like.
- **A name under a card may take two lines**, and a card without a picture shows its name
  where the picture would be.
- **The player's buttons are 36 points across, not 28, and each says its name and its key
  to a pointer that rests on it** (GPUI's tooltip, which a long press on a touch screen
  shows too). The button whose list is open is lit. GPUI puts such a name at the pointer's
  lower right, on the buttons beside, and above the pointer only where the window ends:
  the name of a button of the bar carries empty room under it so that it always ends up
  above the bar.

## Left as it was

- **Sizes for a screen across a room.** Everything is in fixed points, the text 14 and 12
  of them. A setting for a scale, or one that follows a controller's use, is a decision
  about the whole look. (Decided since: six steps to pick from, ADR 0058.)
- **The order of home**: the libraries come last, under every shelf of what is new. (Asked
  since, and it stays: ADR 0058.)
- **A way to the on-screen keyboard without a controller.** Its keys take a click now,
  but only a controller opens it: a touch screen in a browser has no way to type.
- **Tracks are named as the server names them**, the format included ("English - SUBRIP").
- **The grid is packed to the left**, what is left of the width at its right.
- **In a browser there is one weight of one font**, so nothing is bold there: more is more
  to download (ADR 0055).
- **The volume has keys and a mute button, and no slider.**
- **Nothing is read out.** A screen reader finds one picture: GPUI says nothing to one in
  a browser, and little outside one.

## What was seen

| Run | Result |
|---|---|
| gate (format, lints for both targets, tests) | 281 passed, none failed |
| the page, pictures: home, a library, a page, the lists of genre, letter, order and "More" | as described; captions whole, names on cards without pictures |
| the page, 760 points wide | the library's choices give way, "Search" and "More" stay, the line of keys fits |
| the page, signing in to an address without `http://`, and to one where nothing answers | the words under the address field, the keys in it |
| the page, `ctrl-shift-o` | the question, "Stay signed in" lit; enter stays |
| the page, an item that is not there (`?item=`) | the words and "Go to home"; enter is home |
| the page, playing, pointer on a button | its name and key over the bar; the subtitle list titled, its button lit |
| the page, a pretend controller | the line and the page's buttons in its words; clicks on the on-screen keys type; a key from the keyboard turns the line back |
| the page's smoke test, in Chromium, Firefox and WebKit | signs in and plays in each |
| Blit on macOS, a folder | the arrow, the folder, the line of keys |
| Blitfin on macOS: home, `ctrl-shift-o`, playing with the pointer on "Full screen" | the line of keys; the question, `row=0`; the name and `f` over the bar |

Not seen: a long press, "Give up" by a click, any of it on Linux. They are in
`docs/qa-checklist.md`.

## What the review found

| | Finding | Now |
|---|---|---|
| 1 | search had nothing to click | "Search" |
| 2 | a page had no buttons | buttons |
| 3 | the list of more, and skipping intros unasked, were a controller's alone | `m`, "More" |
| 4 | watched, favourite, from the start had nothing to click | the page's buttons; "about" has a mark on the card (second review) |
| 5 | nothing is sized for a couch | left; since then six steps to pick from (ADR 0058) |
| 6 | libraries last at home | left; asked since, and it stays (ADR 0058) |
| 7 | waiting for a code had nothing to click to stop | "Give up" |
| 8 | the on-screen keys took no click | they do; opening them is left |
| 9 | no line of what keys do | the line |
| 10 | a refused sign-in said what a log says, the keys on the wrong field | plain words, by its field |
| 11 | signing out at once | asks |
| 12 | a click beside a list opened what was under it | closes the list |
| 13 | a touch on hidden controls may pause | not looked into |
| 14 | names under cards cut off | two lines |
| 15 | a library's choices bare words, some lists and some not | bordered, each a list |
| 16 | the player's buttons small and nameless, its lists untitled | larger, named, titled |
| 17 | tracks named with their formats | left |
| 18 | a level that failed had nothing to press | "Try again", "Go to home" |
| 19 | the list of more untitled | titled |
| 20 | no volume for a pointer but mute | left |
| 21 | empty tiles | the name |
| 22 | the grid packed left | left |
| 23 | keys in the line not told from words | caps |
| 24 | once a controller, always its words | a key turns it back |
| 25 | Blit: up a folder had nothing to click | the arrow |
| 26 | a field's edge hard to see | brighter |

## The second review, and what followed

A reader who had seen neither the first review nor what was done about it scored the result
25 of 40. It found the first pass to hold, and this besides, which was done:

- **Marking a series, a season or a collection watched asks first**, in a list whose first
  row is "Leave as it is": every item in it changes, and how each was before is not known
  afterwards. A library is not marked at all. It was one press of `w`, or of a button,
  with nothing asked, on anything but a person.
- **A card has a mark that leads to its page**, on the card the keys are on and on the one
  under the pointer. A click on a film plays it, and the page was a right click away,
  which nothing said. The card under the pointer is also edged.
- **The line of keys says what is so for the card the keys are on**: "play", "resume" or
  "open" for enter, and neither "watched" nor "about" on a library, which has neither.
- **A list shows a tick by what is chosen**, the word that opened it is lit while it is
  open, and a list longer than it shows says how many rows it has. A choice that leaves
  some of the library out is edged in the accent, and in a narrow window, where the
  choices give way, the status says them ("12 items · Animation").
- **The list of more is in parts**, a line between them; "Play from the start" names what;
  whether intros are skipped says how it is ("Skip intros automatically: off") and the
  list stays open on that row when it is picked, to say how it is then (ADR 0046).
- **What goes wrong while browsing has a line of its own, in plain words**, under the top
  line, where it was cut off, with "Try again" beside it, which enter and accept do too
  where there is nothing else for them. What the client says of a server that does not
  answer no longer names the address that was asked, query and all
  (`crates/jellyfin/src/error.rs`): it went to the screen, and to the log, against the
  rule that no log has a query.
- **While something plays, the keys are said to somebody at the keys**: the line under
  the title that a controller had, from a key being pressed until the pointer moves.
  Enter pauses, as a controller's accept does. The controls stay while it buffers, which
  only they say.
- Smaller: a cap on a filled button is white (the grey one stood out from the fill by 3.5,
  its edge by 1.1); the on-screen keys' line and the cards to skip and to play the next
  show keys as caps, as every other screen; the key the board is on keeps its colour under
  the pointer; each level in the top line is a way back to it; who is signed in is quieter
  than what can be clicked beside it; Blit says the folder's own name first and where it
  is after it; what a file plays as is "the file as it is"; a screen of its own says a
  whole sentence.

Left, beside what the first pass left:

- A list opens at the end of the top line whatever opened it, not under the word that did.
  The letters are a list of 27 rows.
- Signing in: the password is emptied whatever was wrong (ADR 0028), a field has no cursor
  to move, and an address without `http://` is explained, not completed.
- For a finger: the way back, the choices and a list's rows are under 44 points; a film's
  page wants the mark, which shows on the card the keys are on.
- "(in the picture)" for subtitles that the server draws in. Blit lists folders that have
  nothing to play in them.

| Run | Result |
|---|---|
| Blitfin on macOS through a stand-in that stops answering, a library opened after | "The server does not answer. …", "Try again" with `enter`, the line of keys "try again"; `problem=` without the address |
| the page: a card under the pointer, a click on its mark | the mark and the edge; the page, nothing played |
| the page: a genre picked in a library, the list opened again | 12 items, the choice in the accent, a tick by it, "15 in all" |
| the page: `m`, the row for skipping picked twice | "…: on", then "…: off", the list open throughout |
| the page: `w` on a library's card, then on a series | nothing; then the question, "Leave as it is" lit, and enter leaves it |
| the page: a key while something plays | the line of keys under the title |
