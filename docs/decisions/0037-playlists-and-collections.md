# 0037: Playlists and collections

Status: accepted (2026-12-10). The "collections, playlists (view + play)" of plan §6.2. The
server's folder for playlists was shown before, and empty (ADR 0023).

## Decision

- **Both are folders like any other**: the server lists a folder of playlists and, once there
  is a collection, one of collections among the libraries at home; a playlist or a collection
  opens to what it holds. Nothing new on screen.
- **A playlist comes as it was put together.** Every other level is asked for by name or in
  the order the user chose; a playlist's cards are asked for with no order named, and the
  server then answers in the playlist's own (`GetItems` with the playlist as `parentId`;
  `/Playlists/{id}/Items` answers the same and is not needed). Pages of a hundred keep that
  order.
- **What is picked in a playlist brings the rest along**: it plays, and what follows it in
  the playlist follows it in the player, a movie after an episode and the other way round,
  with the card that says what comes next and the keys for next and previous (ADR 0025). An
  episode picked there does not bring its series; the playlist is what was asked for.
- **In a playlist an episode says which series it is of**, as on home and in a search.
- **A collection is by name, and what is picked in it plays alone.** Its movies have no
  order that somebody gave them.
- **The test server has one of each** (`spikes/fixtures/jellyfin_setup.py`): the playlist
  "Spike Mix" of an episode, the long clip and the 4K movie, in that order, which is not the
  order of their names; the collection "Spike Pair" of two movies.

## Verification

2026-12-10, macOS, against the test server (12.4.0).

| Check | Result |
|---|---|
| asking the server directly | the playlist's three in its own order with no order named, the second alone when asked for one from the second on; by name another order |
| live test | the same through the client; the collection holds its two movies |
| in a window: `end` `enter` at home | "Home › Playlists", one card, "Spike Mix" |
| by controller: `rt` `accept` `accept`, then `rt` | inside, 3 items; the last card is the 4K movie, as in the playlist (by name it would be the episode's place) |
| `enter` on the first, the episode of twenty seconds, and wait | "2/3", the long clip playing, from where it had been left |
| `end` and four `left`, `enter` `enter` | "Home › Collections › Spike Pair", 2 items |

In the picture of the playlist the cards are wide, the episode's reads "Spike Show" over
"S1:E2 · Spike Show S01E02", the long clip has its bar of how far it was watched.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Nothing makes or changes a playlist or a collection**: no adding to one, no taking out,
  no putting in another order, no new one.
- A playlist or a collection is not played from its card: it is opened first.
- Only what has been fetched of a playlist follows: with more than a hundred items and a
  pick made at once, the first hundred.
- The cards of a playlist take their shape from its first item, so a movie after an episode
  shows its wide picture, and after a movie an episode's still is cut to a poster.
- Showing only what is unwatched or the favourites lists the movies inside the collections
  instead of the collections (the folder of collections counts as a library); the folder of
  playlists has neither that nor an order to choose.
- Music in a playlist is listed and does not play (ADR 0023).
- With a collection on the server its folder comes first among the libraries at home, before
  Movies. Scripted runs that go by `end` and `left` still arrive where they did.
- Not run on Linux. No click was made, only keys and a controller's presses.
- 2026-12-25: **the folder of playlists is left out while nothing is in it**, at home and
  so in the bar, which is home's libraries by name: a place to go where there is nothing
  is no place. The server lists the folder to everybody, whether or not they have a
  playlist. Whether it is empty is asked of the folder itself, how many it holds and none
  of them (`Jellyfin::empty_playlists_folder`), together with home's libraries: the
  count a server puts beside a folder has not always been a count. Where that cannot be
  asked the folder is shown. Tried against a pretend server, and in a browser without a
  window with the answer changed on its way to say nothing is there: the bar ends with
  the last library, and `end` is on it. The folder of collections is the server's to
  leave out, which it does until there is a collection.
