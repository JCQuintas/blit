# 0034: Narrowing a library down, and going to a letter

Status: accepted (2026-12-10). The "filters (genre, year, …)" and the "alphabet jump" of plan
§6.2. Unwatched and favourites were there already (ADR 0023).

## Decision

- **A library can be narrowed down to one genre, to one year, or to both.** `g` opens a list
  of the genres, `y` of the years; a click on "any genre" or "any year" at the top right
  does the same. The list's first row takes the limit away again. Arrows move, enter or a
  click picks, escape or backspace closes it with nothing changed. While it is open the grid's
  other keys do nothing (a key context of its own, `BrowseChoice`).
- **What the list offers is what the library has**: the server is asked when the list opens
  (`GetQueryFiltersLegacy`, `/Items/Filters`, which answers genres and years in one), so it
  is never stale and costs nothing until asked for. Years come latest first.
- **The server does the narrowing** (`genres` and `years` on `GetItems`), so it goes together
  with unwatched and favourites and with every order.
- **It lasts while the user is in that library**, pages about its items included. Going back
  home drops it. One genre and one year at a time.
- **`j` opens a list of letters to go to**, and so does "A–Z" at the top right; in it a
  letter's key picks that letter at once, so `j` `m` goes to M. The selection moves to the
  first name at or after the letter, and what is shown stays. The first row, "0–9", is the
  very beginning. Only while names give the order: in any other a letter is no place, and
  neither the key nor "A–Z" is there.
- **The server says where a letter is**: it is asked how many of what is shown sort before
  the letter (`nameLessThan` on `GetItems`, with the same limits as the listing), and that
  count is the place. So it goes by the server's own order, in which "A Lantern" is among
  the L's and numbers come first, and nothing about how the server sorts is repeated here.
  All 26 letters are offered; one that no name begins with leads to the next that has one.
- **`home` and `end` go to the first and the last card**, on every level, and to the first
  and last row of a list that is open.

## Why not

- `GetQueryFilters` (`/Items/Filters2`) gives genres with their ids and no years; `GetGenres`
  and `GetYears` give whole items, one call each. The legacy call is the only one with both.
- Filtering what is already loaded: a listing does not carry genres unless asked to, and the
  parts shown with unwatched or favourites are asked for anew anyway.
- Finding a letter among the names already loaded: a name does not say how it sorts ("The
  Meadow" is under M), and the sort names the server could send along are padded and
  lower-cased by rules of its own.
- Asking for the count with a limit of 0: to a 12.4.0 server that is no limit, and it sends
  every item. One is asked for.

## Verification

- `crates/jellyfin/tests/client.rs`: the call is made for the library with the user's id,
  years in no order come back latest first, an answer without genres is none, and a listing
  names `genres` and `years` only when asked. Against the recorded answer of the test server.
- `crates/jellyfin/tests/live.rs`, against the test server: Movies has the genres "High
  dynamic range", "Slow" and "Test pattern" and the year 2026; "Slow" is the long clip only,
  2025 is nothing, a genre and a year and the way the grid asks for a part give the one movie.
- `crates/blitfin/src/browse.rs`: which row a list starts on and what a row stands for.
- Real runs on macOS, 2026-12-10, read from the check's line (`genre=`, `year=`, and while a
  list is open `list=` and `row=`):

| Keys in Movies | Result |
|---|---|
| `g` | the list: any genre, High dynamic range, Slow, Test pattern; on its first row |
| `g`, down twice, enter | `genre=Some("Slow")`, 1 item, the long clip |
| then `g` again | the list is on row 2, "Slow" |
| then up three times, enter | no genre, 3 items |
| `g`, down, escape | nothing changed |
| `y` | the list: any year, 2026 |
| `y` down enter, `g` down enter | 2026 and "High dynamic range": the 4K movie |
| "Test pattern", then `u` | `shown=unwatched` with the genre still on, 3 items |
| "Slow", escape to home, enter | Movies again with no genre, 3 items |

- The test server got a library for this, "Stacks": 120 small movies whose names spread
  unevenly over the alphabet, with 66 years and fourteen genres (`make-media.sh`).
  `crates/jellyfin/tests/live.rs` reads it in two pages of a hundred, finds "A Lantern" at
  place 56 between "Kelp Burst" and "Lichen Bars", 2 names before A, 56 before L whatever
  the case, 87 before Q where "Russet Bars" is, and 5 Westerns before M.
- `crates/blitfin/src/browse.rs`: a part of a library is asked for underneath it by kind, with
  the genre and the year.
- Real runs on macOS in Stacks, the same day, read the same way (`selected=`):

| Keys in Stacks | Result |
|---|---|
| none | 120 items, on "7 Hills (2001)" |
| `j` | the list: 0–9, then A to Z; on its first row |
| `j` `l` | on "A Lantern (1987)" |
| `j` `m` | on "Marble Bars (1991)" |
| `j` `q`, which no name begins with | on "Russet Bars (2006)" |
| `j` `z`, then `j` enter | on "Zinc Bars (1966)", then on "7 Hills (2001)" again |
| `j`, down three times, enter | on "Cobalt Bars (1999)" |
| `j` `w` | on "Willow Bars (1990)", and nothing marked watched |
| `j`, `end` | the list's last row, 26 |
| `j`, escape | nothing changed |
| `g` `end` enter, then `j` `m` | "Western", 11 items, on "Marble Ramp (1960)" |
| `y` `end` enter | 1960: 2 items |
| 1994 picked, then `j` `k` | 2 items, on "Kelp Bars (1994)" |
| `u`, then `j` `t` | unwatched, 120 items, on "Tundra Bars (1979)" |
| `g`, then `m` | the list of fourteen genres stays as it is |
| `o`, then `j` | latest added first, and no list |
| `end`, then `home` | on "Zinc Bars (1966)", then on "7 Hills (2001)" |

## Not done, not verified

- **Not seen in a window.** The Mac's screen was locked for these runs, where keys arrive
  and nothing is painted. How the list looks, and a click on a row, are still to see.
- The lists of Stacks are longer than their twelve rows (15, 27 and 67), and the keys went to
  their ends; whether the row the keys are on is in view was not seen. Nor whether the grid
  has scrolled to where the selection went.
- A place past what has been fetched so far becomes the last card fetched. Stacks is there
  whole in well under a second, so that was not met.
- Letters are A to Z. A name that begins with another letter is reached by the arrows.
- A click beside the list does not close it; escape does.
- One genre and one year, not several. No filter by tag, rating or studio.
- Not kept between runs, and not per library.
- No page up or down.
