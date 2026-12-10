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

## Not done, not verified

- No countdown and no "next up" card before the next episode starts, and no way to turn the
  following off.
- The run ends with the season: the first episode of the next season does not follow.
- An episode named on the command line (`--item`) or sent by another client still plays
  alone.
- Whether the change from one episode to the next is without a gap was not measured here (the
  mpv tests of ADR 0011 cover the player's side).
- A play request from another client still plays one item (ADR 0022).
- No list of what is queued, and nothing to add to it or take from it.
- Run on Linux since (`docs/linux-runs.md`).
