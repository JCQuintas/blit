# 0065: What the pointer is told

Status: accepted (2026-12-24). The fourth change after the look through every screen that
ADR 0062 tells of: the lists and what is pressed in them. A button said that the pointer
was on it and nothing more, a list did not say how long it was, and a mouse's own button
for going back did nothing.

## Decision

- **Pressed is a state of its own.** Whatever has a ground under the pointer has another
  while the pointer's button is held down on it, a step on: `theme::PRESSED` where the
  ground under the pointer is `RAISED` or `LINE`, `ACCENT_DIM` on a button filled with the
  accent, `ON_PICTURE_PRESSED` and `ROW_PRESSED` over the picture. A card's edge, which is
  `LINE_STRONG` under the pointer, is the accent while pressed. Twenty-one buttons and rows
  and the cards. The rule in `CLAUDE.md` says both now: `hover` and `active`.
- **A list says how far it goes**: `app::scrollbar` (`crates/app/src/scrollbar.rs`), a bar
  at the right edge of whatever scrolls, as long as the part that shows is of the whole and
  never shorter than 28 points. It is lit under the pointer and while held. Taken, it moves
  the list with the pointer, also when the pointer leaves the strip; pressed beside the
  bar, the bar comes there by its middle and is held. Nothing is drawn where everything
  shows. It is there for the grid, home, an item's page, the lists that open over the grid,
  the player's lists and Blit's list of files, whose rows now end where the bar begins.
  It is always there, not only while scrolling: with a controller nothing moves under a
  pointer to wake it, and how much there is should be said to them too.
- **A mouse's button for going back** is the key for it: in Blitfin wherever escape goes
  back, in the player (out of a list first, then out of full screen, then back), and in
  Blit's list, up a folder.
- **The window is no smaller than 320 by 180 points.** Under that nothing could be found in
  it. The player's small window (400 wide) is above it.
- **Where cards are to come there is something meanwhile**: the sign that turns (the
  player's, now `app::turning`) over "asking the server", and afterwards the words for
  nothing having come of it ("nothing here", "nothing is called that", "type what to look
  for"), in the middle of the room and not small beside the name at the top. What went
  wrong keeps its own line there. While there is no card, the line of keys does not say
  what enter would do with one.

## Checked

- Tests: the bar's own (in a window: where it is, a drag also with the pointer off the
  strip, letting go, a press beside it), and the player's test of going back, which now
  also presses the mouse's button for it. `cargo test`: 313 pass.
- Pictures on macOS, of scripted runs against the test server: the grid of 120 after two
  pages down with the bar a fifth of the way; home; the list of more, which fits and has no
  bar; a search with nothing found; a library opened while the server was held still (the
  sign that turns, and its words); Blit's list of 120 folders with the bar beside the rows.
- In a browser (Chromium without a window, the page against the test server), with a
  pointer that a script holds down (`down:` and `up:` in `web/look.mjs`, new for this): the
  bar of the library of 120 lit under the pointer; taken and moved, the list went along,
  also with the pointer far off the strip; a press beside the bar near its end brought the
  list there; "More" held down had the pressed ground, and a card held down the accent at
  its edge.
- `cargo clippy` for the three targets, as before every commit.

## Left

- Nobody dragged a bar by hand outside a browser, pressed a mouse's back button, or made
  a window as small as it goes: the programs' own scripted runs have no pointer to hold
  down, and the tests are of GPUI's window without a screen. Not run on Linux or Windows.
  In a browser a mouse's back button is the browser's own first and may leave the page:
  not tried.
- The pressed colours were chosen by their step from the ones under the pointer, and seen
  for "More" and for a card in a browser. A card that is pressed looks like the card the
  keys are on, for as long as it is held.
- A list's bar was never seen in the player, where no list of the test media is longer
  than the window.
- The bar does not show sections or letters, and a wheel's turn over the strip scrolls
  nothing: the strip is the bar's, not the list's.
- Tab still reaches no button (ADR 0064).
