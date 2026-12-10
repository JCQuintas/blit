# 0034: Narrowing a library down

Status: accepted (2026-12-10). The "filters (genre, year, …)" of plan §6.2. Unwatched and
favourites were there already (ADR 0023).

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

## Why not

- `GetQueryFilters` (`/Items/Filters2`) gives genres with their ids and no years; `GetGenres`
  and `GetYears` give whole items, one call each. The legacy call is the only one with both.
- Filtering what is already loaded: a listing does not carry genres unless asked to, and the
  parts shown with unwatched or favourites are asked for anew anyway.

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

## Not done, not verified

- **Not seen in a window.** The Mac's screen was locked for these runs, where keys arrive
  and nothing is painted. How the list looks, and a click on a row, are still to see.
- Only what the test server has: three genres, one year. A list longer than its twelve rows
  scrolls by the same means as the grid, which was not tried here.
- A click beside the list does not close it; escape does.
- One genre and one year, not several. No filter by tag, rating or studio.
- Not kept between runs, and not per library.
- No jump to a letter yet.
