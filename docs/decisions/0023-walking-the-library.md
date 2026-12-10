# 0023: Walking the library

Status: accepted (2026-12-04). Gives the grid of ADR 0021 the server's own structure: libraries
at the top, and down through whatever opens to what plays.

## Decision

- **The server says what opens and what plays.** `domain::MediaItem` gets `is_folder` (the
  server's `IsFolder`) and `playable` (its `MediaType`, video or audio). The grid opens the
  first and plays the second; it does not decide by kind of item.
- **A level is a listing by parent** (`ItemQuery { parent, sort: Name }`, not recursive). With
  no parent the server lists the libraries (and its folder for playlists), so the top needs no
  call of its own. A library lists its movies or series, a series its seasons, a season its
  episodes.
- **The grid keeps the levels from the top to where the user is** (`Browse::levels`), each with
  its items, selection and scroll position. Enter or a click goes in or plays; escape,
  backspace or the back button in the heading goes up one. The heading shows the path. Going up
  asks the server again, since what was watched below may show above.
- **A picture belongs to an item, which need not be the one showing it.** `ItemImage` names
  its owner. A season without a picture of its own shows its series' (`SeriesId` and
  `SeriesPrimaryImageTag`; the blur hash is listed under that tag). Pictures in the grid are
  kept by owner and tag, so two seasons showing one picture fetch it once.
- **Cards take the shape of what they hold**: wide (16:9) for episodes and for libraries, tall
  (2:3) otherwise, going by a level's first item.
- **Cards say where the user stands**: a check mark on what was watched to the end, a bar along
  the bottom for what was left in the middle, and an episode's number before its name.
- **The fixtures have a show**: two seasons of two short episodes, with a poster for the show
  and a still for each episode (`spikes/fixtures/make-media.sh`), in a library of its own that
  `jellyfin_setup.py` adds. The recorder forgets what was played by hand before it records.
- **A library comes in the order the user chose** (added 2026-12-10): by name, newest first
  (when added), latest release first, or best rated first. `o`, or a click on the order at the
  far end of the top line, goes to the next; the list starts again from its top. The order is
  one for all libraries and each has the one direction that suits it. It applies where what is
  listed belongs to a library or a folder (`ItemKind::Folder`); seasons, episodes and what a
  search finds keep their own order. It is kept between runs among the settings, under
  `library-order`, read and written off the UI thread.

- **A library shows everything, what is still to watch, or the favourites** (added
  2026-12-10): `u`, or a click on the choice next to the order, goes to the next. As with the
  order it is one choice for all libraries and applies where what is listed belongs to a
  library or a folder; unlike the order it is not kept, and a new start shows everything.
- **What is shown in part is asked for differently, because the server gets it wrong
  otherwise.** A Jellyfin 12.4.0 server filters a plain listing of a library (`GET /Items`
  with `parentId`, not recursive, `filters=IsUnplayed` or `IsFavorite`) by marks as they were
  at some earlier time: a movie just made a favourite is not among the favourites, and a
  movie the same answer calls watched is listed as unwatched. Waiting does not change it;
  `isFavorite=true` and `isPlayed=false` do the same. Asked recursively it goes by the marks
  as they are. So with a choice other than everything Blitfin asks for all movies and series
  underneath (`recursive` with those two kinds, which also keeps the library's own folder
  and the episodes out of the answer). A library with folders in it is therefore shown flat
  while it is shown in part.

## Verified

- What is shown (2026-12-10), against the same server: with the first movie marked watched
  and a favourite, `u` lists the other two, `u` again lists that one, `u` again all three; in
  Shows, unwatched lists the series, and going into it shows both seasons. A live test marks
  an episode and looks for it among the favourites and among what is unwatched, before and
  after; a test with recorded answers checks which filter is named and that none is named
  for everything. What the server does with a plain listing was seen with a script, not
  pinned in a test: a test of somebody else's fault fails the day they mend it.
- The order (2026-12-10), against the same server: in Movies the first card by name is "Spike
  4K HDR10" (the server sorts names with numbers by their value, 4 before 1080), after `o` it
  is "Spike Long 480p", added last; a new run opens Movies in that order, and the settings
  file says `added`; among a series' seasons `o` does nothing; three more presses come round
  to by name. A live test asks in all four orders and compares newest-first with what "latest"
  lists. Release date and rating were only seen to be accepted: the fixtures have neither.
  (They have both since ADR 0031, and a live test checks which movie each puts first.)

Against the local Jellyfin 12.4.0 server:

- Asked of the server directly: a listing with no parent gives Movies, Shows and Playlists, in
  that order whatever the sort; children come by parent id; `IsFolder` is true for libraries,
  series and seasons, and `MediaType` is `Video` for movies and episodes; seasons have no
  picture tag of their own.
- Recorded and tested: the top level, the seasons and the episodes as the client reads them,
  including the season's picture being its series'.
- Blitfin on macOS, by scripted keys:

| Run | Result |
|---|---|
| start | `Home`: three wide cards, two with the libraries' pictures |
| into Movies | the three posters; later, with the long clip left at 93.6 s of 360, a bar a quarter along its card |
| Shows, the series, its seasons | `Home › Shows › Spike Show`: two seasons, both showing the series' poster |
| down to the episodes | `… › Season 1`: two wide stills, labelled `1.` and `2.` |
| back up twice (escape, backspace) | at `Home › Shows` |
| play the second episode, leave after 4 s | back in Season 1 with that episode selected and a check mark on it |
| play the first episode | plays |

## Not done, not verified

- (The first two came with ADR 0026.) No home screen in the plan's sense: no "continue
  watching", "next up" or "latest".
- (A page about one item came with ADR 0031; it is asked for, and picking still plays.) No
  detail page: a movie or an episode plays at once, with no overview, cast or choices first.
- (Search came with ADR 0029, the order and unwatched or favourites on 2026-12-10, genre,
  year and the jump to a letter with ADR 0034.) No
  filter by genre or year and no jump to a letter; those want a panel to choose in. What is
  shown in part lists movies and series only. A series is not offered "play next unwatched".
- The shape of a level's cards is guessed from its first item, which is wrong for a mixed
  folder.
- Music is listed and does not play: audio items are refused with a line in the log.
- (A playlist and a collection came with ADR 0037.) The server's folder for playlists is
  shown although it is empty here; what a playlist looks like inside was not tried.
- Run on Linux since (`docs/linux-runs.md`). Only keys were used, no click.
