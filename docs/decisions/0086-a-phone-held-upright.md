# 0086: A phone held upright is a narrow window, and the screens are laid out for one

Status: accepted, 2026-12-27. Tried in the SDK's emulator (Android 16, 411 points wide),
on a simulated iPhone (iOS 26.3, 402 points wide) and in a browser without a window. Not
on a device.

## Context

From the app on a phone, with 0085's two:

> it would probably be nice to have a "vertical optimised layout" for mobiles

Nothing is drawn bigger than as if the window were 640 by 360 (0058), so a phone held
upright, 360 to 430 points wide, is a window 22 to 27 rem wide at the first step: the
screens were made for one twice that and gave way only where they had to. What that
looked like, on the emulator:

- Settings' rows ran off the right edge: what a row is set to and its switch were out of
  view. The list was as wide as its longest line.
- 48 points at either side, a quarter of the screen.
- The bar had the mark, the search and the face. The libraries were reached from the row
  at the end of home, or not at all from inside one.
- A row showed one wide card and half of the next, with two signs over it for going
  along, which a finger has no use for.
- A library stood two big posters across.
- The buttons of a top stood at its left, as wide as their words.

What the programs people know do on a phone (0067's rule): Netflix, Disney+, Prime Video
and Jellyfin's own app keep some 16 points at the sides, show two wide cards or three
posters and a part of the next, which says that the row goes on, have three posters
across a grid, the button that plays as wide as the screen, and no arrows over a row.
Netflix and YouTube have the places as a line of names under the top that goes along.
Most have a bar along the bottom as well; that was not taken (below).

## Decision

A window under 640 points wide (`app::size::NARROW`, what `browse.rs` had for itself) is
laid out for a hand. No screen is another screen for it: the same parts, with other
lengths.

- **16 points at the sides**, where a wider window has 48: `app::size::edge(width)`,
  which Blitfin's screens and Settings ask instead of a length of their own.
- **The bar keeps the places.** Home and the libraries by name are a line between the
  mark and the signs that goes along under a finger or a wheel where they do not all fit,
  in a window of any width. A narrow one has the mark without the name beside it and 16
  points between the bar's parts. The keys and a controller go along the names as before
  (0081), now in a narrow window too, and the name they are on, or else the one the user
  is at, is brought into view with the line around it: once for each, so that the line
  stays where a finger drew it.
- **A row shows that it goes on**: two wide cards and a third of the next, or three
  posters and a third (`Shape::in_row`), no bigger than in a wide window. A library
  stands three posters across (`least`: a poster may be 0.85 of its size there).
- **Where a finger is the pointer a row has no signs for going along it**
  (`platform::by_finger()`, what `keyboard()` asked already): a finger draws the row. A
  narrow window with a pointer keeps them.
- **The button a top is about is as wide as the words over it**: home's two share the
  width, an item's page has the one that plays across and the rest under it.
- **Settings' list is no wider than the window**, so a row's end is in view, and what a
  row does is said under its name in as many lines as it takes, as in any window without
  room beside the rows. The line of subtitles stands over the rows there, where it stays
  while they go up and down, in a window at least 600 points high: not on a phone held
  wide, which has no room for both.
- `design/blit.css` has the same as rules for a page under 640 pixels wide, where a rem
  is 16 pixels again.

## Not taken

- **A bar along the bottom.** It would be a second way to the same four places on one
  kind of device, with its own keys and its own state, and the list under the face is
  one touch away. To be looked at again with somebody who uses it on a phone.
  (Looked at again the same day, by who uses it: taken, 0087, and the bar across the top
  is not in a narrow window any more, nor its form there, the mark alone and 16 points
  between its parts. The line of names that goes along stays for a wide window with
  many libraries.)
- **A phone held wide** stays as it was: it is a wide, low window, which the screens
  were made for.

## Known to be missing

- A library's "Filter" and "Sort" are in the list under the face in a narrow window,
  not on its head. (On its head too since 2026-12-27: docs/decisions/0088.)
- The form to sign in, the search and the player were looked at and left: they fit.
- Blit has no narrow window to speak of; its list keeps its 48 points.
- A wheel that only goes up and down does not draw the bar's names along in a narrow
  window on a desk: the keys do, and a pad that goes sideways.

## How it was checked

| Run | Result |
|---|---|
| the gate (`cargo fmt`, `clippy`, `test`, and `clippy` for a browser and for Windows) | clean, 378 tests |
| emulator, phone, upright: home | the mark, "Home", "Collections", "Movies" and more to draw along, the search, the face; the top's two buttons share the width; rows of two wide cards and a part of the third, no signs over them |
| the same: a row of many drawn sideways with a finger | goes along, and stays |
| the same: "Movies" touched in the bar, its first film | three posters across; the page's "Play" across the width, its two marks under it; back twice is home |
| the same: Settings, its three sections | every row whole, what it is set to and its switch in view; "Subtitles" has the line of them over the rows |
| simulated iPhone, upright: home, and a pretend finger drawn along its second row (pointer events of a touch, sent in the page) | the same layout inside what the screen's corners leave; the row goes along |
| a browser without a window, as a phone's, 412 by 915 | as the emulator |
| the same with a pretend controller: up, four to the right, accept | the line around "Stacks", whole and in view; the library, 120 items, three across, "Stacks" lit in the bar |
| the same with a pointer, 500 by 800: the keys along the bar to its end and back | each name in view with its line whole; the rows keep their signs |
| 1280 by 720, and a phone held wide (915 by 412) | as before: the name beside the mark, every place where it stood, 48 points, nine posters across, the chips on a library's head |
