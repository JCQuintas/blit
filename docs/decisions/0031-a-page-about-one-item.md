# 0031: A page about one item

Status: accepted (2026-12-10). "Detail: movie, series, season, episode; cast/crew; … similar
items" from plan §6.2, as far as it goes here.

## Decision

- **Enter still plays; the page is asked for.** `i` on a card (alt-enter too, which also works
  while searching, where letters are the search), or the other mouse button, shows a page
  about that card's item. Picking a card goes on doing what it did: it opens what opens and
  plays what plays. So nothing that was two keys away is now three, and the page is there for
  whoever wants to know more first. A library has no page.
- **The page is a level like the others** (`Level::about`): its first card is the item itself,
  the cards under "More like this" are what the server finds to be like it. So everything a
  card can do, it can do there: enter plays or opens, shift-enter starts over, `w` and `f`
  mark, `i` on a card that is like it goes to that one's page, escape goes back.
- **Next to the item's card, in words**: its name; a line of facts (year, length, the age it
  is for, the rating out of ten, genres); the tagline; the plot; who is in it and who directed
  and wrote it, the first eight of each; and what enter will do, with where the user left off.
  What the server does not know is left out, not shown as empty.
- **Two requests**: `GET /Items/{itemId}` for the item in full (`Jellyfin::details`, into
  `domain::Details`) and `GET /Items/{itemId}/Similar` (`Jellyfin::similar`, twelve at most).
  If the second fails the page stands without it. The card is shown at once from what the
  listing had; the words come with the answer.
- **The fixtures say something about themselves now.** `spikes/fixtures/make-media.sh` writes
  a `movie.nfo` next to each movie and a `tvshow.nfo` for the show: a plot, a tagline, genres,
  people, a rating, a date. They carry no title, so the items keep their names. Dates and
  ratings are chosen so that each of the four orders of a library (ADR 0023) has a different
  first item.

## Verified

Against the local Jellyfin 12.4.0 server, on macOS:

- The server reads the files: the 4K movie comes with its plot, two genres, 8.1, "PG", its
  tagline, three people (a director's part is an empty text, read as none), and another movie
  as similar to it. Recorded, and read back in a test; a live test asks the same.
- `i` on the first movie of the library: `2026 · 30 s · PG · ★ 8.1 · Test pattern, High
  dynamic range`, `With Ada Example (The Set), Benoit Example (The Edge)`, `Directed by Grace
  Example`, "enter plays it"; enter there plays it.
- Down to the card under "More like this", `i`: that movie's page, one level further.
- The long clip left at 90 s, from home: "left off at 1:30 · enter goes on from there ·
  shift-enter starts it over"; enter was at 93.29 s after about three seconds, shift-enter at
  3.46 s.
- Search for the show, alt-enter: its page, "enter opens it"; enter: its two seasons.
- `w` on a movie's page: "watched · enter plays it again"; `w` again: "enter plays it".
- Sorting a library by rating puts the 4K movie first and by release date the 1080p one, in
  a live test (ADR 0023 had those two orders only as accepted by the server).
- Tests: the lengths, the line of facts with and without each fact, the credits, what the
  hint says for each state.

Linux: see `docs/linux-runs.md`.

## Not done, not verified

- (Cards for them, and what somebody is in, came with ADR 0036.) **People are names.** No
  pictures of them, no page of what else somebody is in, though the server sends an id and a
  picture tag for each.
- **No backdrop behind the page, no seasons or episodes on a series' page, no list of the
  streams** (which audio and subtitles there are, what the file is). No choice of version or
  quality before playing.
- (Mended the same day: an episode brings its season from anywhere, ADR 0025.) **An episode
  played from its page plays alone**: the rest of its season does not follow, as it does from
  the season.
- The other mouse button was not pressed by anybody: the scripted check has keys only.
- A long plot runs as long as it is; nothing folds it.
- Going from a series' page into the series shows its name twice in the line at the top.
- Whether picking a movie should show its page first, as other clients do, is a question for
  whoever uses it (`docs/qa-checklist.md`). Asked on 2026-12-17: it plays at once, as here
  (ADR 0058).
