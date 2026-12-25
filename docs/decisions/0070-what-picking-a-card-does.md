# 0070: What picking a card does

Status: accepted (2026-12-25). Asked for after a look at the program: "We need to
differentiate detail vs play. Eg: clicking on \"next up\" for series episodes plays it,
same for \"continue watching\" in a movie. But new movies/shows that were never watched or
have new seasons need to go into their \"show/film\" page instead of playing directly.
Then in the \"shows\" page, clicking a show should go to the \"show\" page, not to \"select
seasons\". And a movies page should go to the movie page, not play it." And: "Sections
need spacing between them."

It takes back what was asked on 2026-12-17 and written into ADR 0023, 0031 and 0057: that
picking a film plays it at once, its page a second button away. Since then the page became
a place to be (ADR 0068: what goes on next, seasons in a row, who is in it), and a click
that starts a film nobody had read a word about was the surprise. The programs people know
do what is asked for here: a card in a row of what one is in the middle of plays, any
other opens the title's page, where the lit button plays.

## Decision

- **A card opens its page.** A film's, a series', a season's, an episode's: with a click,
  `enter` or a controller's accepting button, in a library, in a search, among what
  somebody was in, in "More like this", and at home in the rows of what is new. On the
  page the keys are on the button that plays, so playing is the same key once more.
- **A card plays where its row is about going on**: home's "Continue watching" and "Next
  up", a season's episodes on the season's page, a page's own card, and in a playlist,
  where what follows it there plays after it. One rule by place, not by kind
  (`plays_when_picked` in `crates/blitfin/src/browse.rs`).
- **A series is not gone into as a folder any more.** Its page has its seasons as a row,
  and a season's page its episodes: the grid of seasons that a series' card led to is
  gone. Libraries, collections and playlists are still gone into.
- **A page of a series or season always has a button that plays.** What comes next, as
  the server says; and where it says nothing, after the last episode, the first one
  again. The button that said "Seasons" and led to the grid is gone with the grid.
- **The sign at a card's corner** (ADR 0057) is the way to the page of a card that plays
  when clicked. A card that opens its page when clicked has none: it would do the same.
  The other mouse button and `i` still ask for the page everywhere.
- **Home's top** keeps two buttons for what plays, "Play" or "Resume" and "More info",
  whichever row the card is in: they say what they do. A series or a season has "More
  info" alone, in white.
- **The line of keys** says "open" for the accepting button where a card opens its page,
  and names the button for the page only where the card plays.
- **Playing at once from anywhere** stays: `shift-enter`, and "Play from the start" in
  the list of more, play a card from its beginning wherever it is.
- **A season says whose it is** away from its series: "Some Show" over "Season 2", on its
  card at home and at the top of its page, where "Season 2" alone was anybody's.
- **Rows stand apart.** 28 points after each row of cards, at home, on a page and in what
  a search found: a row's name was as near to the row above as to its own cards.
- **The bar says which library a page is in** (asked for the same day: "when seeing a
  movie detail, or a series detail, the correct \"header\" title should be selected, as
  if in the \"movies\" page"). A page come to from home or from a search had no place lit
  in the bar, and one come to from another library the wrong one. The server is asked
  what the page's item is in (`GET /Items/{itemId}/Ancestors`, `Jellyfin::within`), and
  the library among the answer is the place that is lit: by where the item is, not by
  its kind, since a server can have several libraries of films.

## Not done

- A sign to play at once on a card under the pointer, as the server's own page has. The
  way there is two clicks, and nothing over a picture says that it plays (ADR 0067).
- A setting for which of the two a card does.

## Tried

Headless, as a page (`node web/look.mjs`), with half a film seen and one episode watched
on the test server: `enter` on the card in "Continue watching" played from the middle;
`enter` on a card under "Latest in Movies", in the Movies library and on an episode a
search found opened its page; `enter` on the series in Shows opened its page, `down
enter` a season's, and its episodes carry the corner's sign. `plays_when_picked` has a
test. The bar: a film's page from home lit "Movies", a season's from home and an
episode's from a search lit "Shows"; the live test asks what a series is in and finds
its library there. By hand: `docs/qa-checklist.md`.
