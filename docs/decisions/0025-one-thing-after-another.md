# 0025: One thing after another

Status: accepted (2026-12-04). The plain half of "next-up autoplay" in plan §6.3: an episode is
followed by the next of its season. The session could do this since ADR 0008; this is what was
missing above it.

## Decision

- **A source opens a run of items** (`app::Opened { items, start }`), not one. The window is
  called after the one playing.
- **Blitfin plays a season from the episode picked**: picking an episode queues the playable
  items of its level in their order and starts at the one picked, so the next follows and the
  previous can be gone back to. Anything else, a movie say, plays alone. Each item starts from
  where the user left off in it, and the server is told about each as it starts and stops.
- **The player offers next and previous when there is more than one item**: two buttons beside
  pause, and the keys `n` and `p`. Both are the session's `Next` and `Previous` commands, which
  another client's remote control reaches too (ADR 0022).
- **The player says when it is over** (`app::Finished`): playback went idle after something
  played, and not because of a problem. Blitfin goes back to the grid on it; Blit stays as it
  is.
- **What the source says about delivery is kept per item**, so the line at the top speaks of
  the item playing and not of the next one, which is asked about ahead of time.
- The next item is handed to the player before the current one ends, as the session already
  did (ADR 0008, 0011); nothing new there.

- **Shift-enter starts over** (added 2026-12-10). Enter goes on from where the user left off
  in what is picked; shift-enter plays it from the beginning. Only the item picked: the ones
  that follow it still go on from where they were left. Seen on the long clip left at 93.5 s:
  enter was at 96.83 s after about three seconds, shift-enter at 3.50 s.
- **An episode brings its season from wherever it is picked** (added 2026-12-10). Picked in
  its season, the season is there. Picked elsewhere (home's "Next up" and "Continue
  watching", a search, its own page), the season is asked for first, by the id the episode
  carries (`MediaItem::season`, the server's `SeasonId`), with the listing a season's level
  uses; then it plays as it would have from there. If the season cannot be listed, the
  episode plays alone. A second pick while the first still waits takes its place. Seen:
  "Next up" from home plays as item 2 of 2; the first episode found by a search runs on into
  the second; from an episode's page, `p` goes to the one before. Tested: which episodes come
  along and where the run starts, and that an episode not among what was listed plays alone.

- **An episode brings its series, not only its season** (added 2026-12-10, replacing the
  two entries above where they say "season"). Wherever an episode is picked, its season's
  level included, the episodes of its series are asked for first, by the id the episode
  carries (`MediaItem::series`, the server's `SeriesId`): everything of kind episode under
  the series, by sort name, which the server makes of the season's and the episode's numbers.
  All that play are queued and the one picked starts, so the last episode of a season is
  followed by the first of the next, and `p` goes back across seasons. If the series cannot
  be listed, or the episode is not in what comes back, it plays alone. Asked of the test
  server (12.4.0): S01E01, S01E02, S02E01, S02E02, in that order.
- **What follows is said before it starts** (added 2026-12-10). In the last ten seconds of
  what plays, a card above the control bar names what comes next and counts the seconds
  down. "Play now" on it is the `Next` command (`n`, as always). "Stop after this", or
  escape while the card shows, takes everything after the current item out of the queue:
  the card goes, nothing more is fetched ahead, and at the end the player says it is over.
  Escape does what it did before whenever the card is not there. The card is the player's,
  so Blit shows it between files too. It is not shown for an item that is set to repeat, nor
  under an open list of tracks or qualities. The seconds are of the item, not of the clock:
  paused they stand still, and at another speed they pass faster or slower than they say.

## Verified

- Tests, in GPUI's test window with the fake player and two items: the second plays when the
  first ends, without anyone asking; `p` and the next button move between them; the end of the
  last is said once; one item alone has neither button and `n` does nothing.
- Blitfin with real mpv on macOS, on the show's first season (two episodes of 20 s):

| Run | Result |
|---|---|
| play the first, step forward, wait | the second plays by itself (`item 2/2`, 3.88 s in); the server has the first as played |
| play the last, step forward, wait | back at the grid, in the season |
| play the first, `n` | the second plays |
| play the second, `p` | the first plays |

- A series (2026-12-10), Blitfin with real mpv on macOS, two seasons of two episodes:

| Run | Result |
|---|---|
| S01E02 found by a search, stop 14 s in | `item 2/4`; the card says "Spike Show S02E01 in 6 s" |
| the same, left to run | S02E01 plays (`item 3/4`, 8.12 s in) |
| S02E01 found by a search, `p` | S01E02 plays (`item 2/4`) |
| S02E02 found by a search, left to run | back at the search when it ends |
| "Next up" on home | `item 2/4` |
| S01E02 picked in its season | `item 2/4` |

- The card (2026-12-10), tested with the fake player and three items: nothing is offered with
  30 s left; with 5.5 s left the second is, "in 6 s"; a click on "Play now" plays it and
  offers nothing at its beginning; escape with the card up takes the third from the queue
  and from the player (`clear_appended`, nothing else), and the end of the second is then
  the end, said once.
- Blitfin with real mpv on macOS, the first episode found by a search:

| Run | Result |
|---|---|
| stop 15 s in | the card is in the picture, above the bar: "Next in 5 s", "Spike Show S01E02", both buttons; `next=Some("Spike Show S01E02 in 5 s")` |
| nothing pressed | the second plays (`item 2/2`, 3.04 s in) |
| escape 13 s in, stop 3 s later | still the first, now `item 1/1`, `next=None`, 16.33 s in |
| escape 13 s in, wait past the end | back at the search |
| `n` 13 s in | the second plays (`item 2/2`, 2.83 s in) |
| escape 5 s in, before the card | back at the search at once, as before |

## Not done, not verified

- "Stop after this" holds for what is playing; there is no setting that turns the following
  off for good. The card cannot be put away without deciding, has no picture of what
  follows, and was not clicked with a real mouse (only in the test window).
- The series comes in one answer, however long it is. Specials (season 0) sort first, not
  where they belong among the others. Episodes the server lists but has no file for were not
  tried; only what plays is queued.
- An episode named on the command line (`--item`) or sent by another client still plays
  alone.
- Whether the change from one episode to the next is without a gap was not measured here (the
  mpv tests of ADR 0011 cover the player's side).
- A play request from another client still plays one item (ADR 0022).
- No list of what is queued, and nothing to add to it or take from it.
- Run on Linux since, the card and the next season included (`docs/linux-runs.md`).
