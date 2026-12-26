# 0077: A row of several lists them all, and Blit has Settings too

Status: accepted (2026-12-26). Asked for, in three messages: "we should be able to select
the outline color as well"; "buttons should be stable, like, the video quality, jump bank
and forth, etc, where we select between options. With a controller/tv remote, we can leave
it as is, but when using a mouse/keyboard, it would probably be best to show a select
instead? So we can see all options at once"; "why doesn't blit have subtitle/general
options as well?"

## What was wrong

- A row of several (0073) had its two ways to turn it either side of what it was set to.
  A longer name pushed the one before it to the left, so what was pressed moved under
  the pointer with every press, and from row to row the two stood at different places.
  Nothing showed what else there was to pick: "1080p" said nothing of "4K" or "480p"
  until it was gone through.
- The screen was written in Blitfin's crate, for Blitfin. Blit had how subtitles look
  only in the player's list, to be found while something played, and no way at all to
  say how big everything is drawn: it never drew at any step but the first.
- What is around the letters (0069) was black, whatever the letters' own colour.

## Decided

- **A list of all of them, for a pointer and for the keys.** A click on a row of several,
  or `enter` or `space` on it, lists what it can be under the row's end: every name, a
  tick at what it is, the selection on that one. `up` and `down` go through the list and
  no further than its ends, `enter` picks and puts it away, `escape` puts it away with
  nothing picked, and so does a press anywhere else, which does nothing more. The pointer
  takes the selection in the list as everywhere (0074). It is what a system's own
  settings do for one of several: a pop-up button on a Mac, a drop-down on Windows and in
  GNOME, each with a mark at what is picked. `left` and `right` on the row still set it
  one back and one on without the list. The sign at the row's end, a small arrow down,
  is on every such row and stands in one place whatever the row is set to.
- **A controller goes through them where they stand**, as it did: its button to accept is
  the next and round, its ways to move one back and one on, and the two signs for that
  show on the row the selection is on. They now stand as far apart as the row's longest
  name needs (counted in letters, nine and a half points to each: near enough, not
  measured), the name in the middle between them, so they hold still too. A list that a
  pointer opened is the controller's to go through and pick from. Which of the two a row
  shows goes by what was last used (`pad::InUse`): a key pressed, and it is the list's
  sign again.
- **What goes round.** Going on from the last comes to the first for what is not from
  less to more: the subtitles' colour, weight, edge, edge's colour and background. The
  quality, the jump, the opacity and the position stop at their ends.
- **The screen is both programs'**: `app::settings` (`crates/app/src/settings.rs`). A
  program says what its rows are, each with what reads it and what sets it (`Row::switch`,
  `steps`, `several`, `does`; `Section`), and the screen knows nothing of where a row's
  setting lives. What both have is there: `subtitle_section()`, the subtitles' size and
  the seven parts of their look with the line of them beside the rows, and `size_row()`.
  Blitfin's `settings.rs` is down to its own rows and the picture the line stands on.
  Keeping the sizes went the same way: `app::size::keep`.
- **Blit has Settings**: "Subtitles" and "General", which is "Size of everything" and the
  version under it. `cmd-,` (`ctrl-,` off macOS), "Settings…" under "Blit" in the menu
  bar on a Mac, a sign to click in the corner of the screen with nothing to play and at
  the end of the bar over the list of files, and a controller's start button on both
  (which at the first was a second button for the list; the one to accept is still
  that). It shows over the screen it was asked for at, and back from it is there again.
  Not over what plays: the player's own lists have what is about it. Blit keeps the size
  beside the volume and the subtitles' look, and draws at it (`size::fit`), which it did
  not before. A scripted run keeps none of it and says `screen=settings` with what
  Blitfin's says.
- **The edge has a colour**: black, as it was, grey, white, red or blue, a row after
  "Edge" in Settings and in the player's list. It is the seventh word kept (0076): six
  words are read with black. **mpv**: `sub-outline-color`, and for a shadow
  `sub-back-color`, which is the shadow's colour while there is no box (mpv 0.42 has
  `sub-shadow-color` only as another name for it); with a box behind the words the box
  is what shows. **A browser**: the `text-shadow` that draws the line or the shadow, in
  that colour.

## Not done

- **Any colour.** Five by name, as the letters have four: a row here is one of several,
  and nothing in the programs picks a colour from all of them.
- **The list in the player.** The player's own lists step a look on when it is picked,
  as before: they are lists already, over a picture, and a list over a list is one too
  many. Their arrows did not move.
- **Typing in the list** to get to a name. The longest has five.
- **Blit's Settings over what plays.**

## How it was checked

The screen in GPUI's test window (`cargo test -p app settings`): `enter` lists, the keys
go through it and no further, `enter` picks, `escape` picks nothing, `left` and `right`
go round or stop as said; a click lists, a click on a name picks, a click elsewhere puts
it away and sets nothing under it; a controller's presses go on without a list, and pick
from one that is open. Blit's root the same way (`cargo test -p blit`): the sign, the
key and a controller's start open it from the start and from the list of files, a change
there holds, and back is where it was asked for. mpv says back the edge's colour
(`cargo test -p player-mpv`).

In a browser without a window (`web/look.mjs`, Chromium, the test server), Blitfin's:
the lists of "Video quality", "Jump back and forward", "Edge" and "Edge colour" by the
keys and by the pointer, a name picked by a click and the line beside the rows drawn
with it, a click elsewhere; a pretend controller's rows with the two signs; a window 760
wide. Not tried: Blit's Settings in a window of its own on any system (its screen is the
one seen in the browser, its start screen's sign was seen in the design page only), a
real controller, mpv's picture with an edge of another colour.
