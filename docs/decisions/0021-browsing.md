# 0021: Browsing, and one window for it and the player

Status: accepted (2026-12-04). The first screen of Blitfin that is not the player: what the
server has, to pick from. It is far from §6.2 of the plan; what is missing is listed below.

## Decision

- **The player is a view** (`app::PlayerView`), not a window. `app::run` opens the program's
  window around whatever root view it is given; `app::play` is the root Blit uses, a player and
  nothing else. `PlayerOptions` says whether there is somewhere to go back to: then a back
  button shows and escape, out of full screen, asks to leave (`app::Back`). The view goes on
  playing until it is dropped.
- **Blitfin's root view** (`crates/blitfin/src/root.rs`) shows one of: signing in, why that
  failed, the grid, the player. The grid is kept while something plays, so going back finds it
  where it was; it asks the server again then, because where the user left off has changed.
- **A player per playback.** Picking something makes a new `PlayerView` with its own mpv and
  session; going back drops it. Simple, and enough for video. A session that outlives the
  screen (music, a small player over the grid) will have to move out of the view.
- **`Connection`** (`crates/blitfin/src/server.rs`) is the signed-in server, shared by the grid
  and by what plays. `Playing` is one of its items as a `Source` for the player.
- **Leaving the player does not wait for the server.** The report that playback stopped is
  sent on the network threads while the grid is already back. Only the end of the program
  waits for it, at most three seconds, in an observer of the program's quitting; if the player
  is still open then (quit with the window open), it is stopped there first.
- **The grid** (`crates/blitfin/src/browse.rs`): movies and episodes by name, in rows of as
  many cards as fit, only the visible rows built (`uniform_list`). Arrow keys move a selection,
  enter or a click plays. All items are fetched, a hundred at a time.
- **Pictures in the grid.** A card first shows the blur the server sent with the item, then
  its poster, asked for at the card's width in device pixels. Both go to GPUI as encoded files,
  the blur as a tiny BMP made from the decoded hash, so GPUI decodes off the UI thread and no
  image library is needed here. Posters come through `images::Images` with a `FileBlobs` cache
  under the cache directory (`BLITFIN_CACHE_DIR` moves it).
- **Decoded pictures are bounded**: beyond 150 (and a quarter more before anything happens),
  the ones not on screen for longest are let go of, the decoded copy and GPUI's texture
  included. They come back from the disk cache when scrolled to again.
- **Scripted runs can do more** (`app::Check`): among the keys, `wait:<seconds>`, `close`
  (the window's close button) and `quit` (the system's Quit). Without `--item` the verdict is
  about the grid: it passes if there are items and nothing went wrong.
  `BLITFIN_SLOW_PICTURES=<ms>` holds every picture back, to look at what shows meanwhile.

## Verified

With real mpv and the local Jellyfin 12.4.0 server on macOS, through scripted runs:

| Run | Result |
|---|---|
| no `--item` | grid of the three movies with their posters; three files in the picture cache |
| pictures held back 8 s, fresh cache | the three blurs, right way up, where the posters go; arrow key moved the selection |
| select the third, enter, 4 s, escape | back at the grid, the third still selected |
| the same with 30 s of steps before escape | the server has the clip left off at 34.6 s |
| pick it again from the grid | playback starts there: 38.46 s after about 4 s |
| the same, closing the window instead | program ends with 0; left off moved from 38.5 s to 73.0 s |
| the same, quitting with the window open | program ends with 0; left off moved from 73.0 s to 107.7 s |
| `--item 1080p` | plays at once, with a back button; escape leads to the grid |
| `--item` with a name nothing has | says so, exit code 1 |
| Blit | as before; escape does nothing there |

The same on Linux, in a throwaway Arch container under headless sway on the NVIDIA machine of
ADR 0017, at the commit that added the grid. Blitfin reached the Mac's test server through an
SSH tunnel for the length of the run.

| Run | Result |
|---|---|
| format, lint, tests, build | clean; 147 tests pass |
| Blit, `right right down` | 25.83 s after 6 s, volume 0.95; the bar and its icons over the picture |
| Blit, `space m f` | paused and muted |
| Blitfin, no `--item` | the grid with the three posters on its own dark background |
| select the third, enter, 4 s, escape | back at the grid, the third selected |
| select the second, enter | plays; back button, line and bar over the picture; 119 frames in 4 s |
| play the first, go back, play the second | the second plays: 179 frames. A second player in one run works |

Tests: the player's back button and escape ask to leave and leave playback alone, and a player
with nowhere to go back to offers neither; how many cards fit; which pictures go first; telling
picture formats apart; the blur as a BMP; the scripted steps.

## Not done, not verified

- On Linux only Wayland under sway, and only by scripted keys. Not X11, not GNOME or KDE, and
  full screen was pressed but cannot be told apart from a tiled window there.
- (Libraries, series and seasons came with ADR 0023.) No home screen, no libraries, no series
  and seasons (episodes are in one flat list with the movies), no detail page, no search, sort or filter, no watched marks or progress on cards.
- No sign-in screen: the server and user still come from the command line.
- No GPUI test drives the grid: that needs a server to stand in for, which is not built.
  The grid was only driven through scripted runs, with keys; no click on a card was made.
- The bound on decoded pictures was not reached with three items; only its choice of what to
  drop is tested.
- Scrolling was not exercised: three cards fit on one row.
- A picture that fails to load leaves the blur, and only the log says so.
