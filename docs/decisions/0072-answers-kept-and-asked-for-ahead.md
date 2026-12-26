# 0072: Answers kept, and asked for ahead

Status: accepted (2026-12-26). Asked for: "can we now work on smarter behaviour? Like, the
movie data doesn't change often, so we can cache that and update once new data is
available. Also when hovering or selecting an item with the controller (eg: if
selection/hover held for .5s, then we load the probable future data of the hovered item in
the background so the application feels more snappy)".

Until now a screen asked the server when it came on, and showed a card and nothing else
until the answer was in, every time, for what it had shown a minute before too. A page
about a series was five requests one after the other, and home three and one more to a
library.

## Decision

- **What the server answered is kept, and shown at once the next time.** Home's rows, the
  first page of a library, a folder, a playlist or what somebody was in, an item's page,
  and whether the folder for playlists is empty (`crates/blitfin/src/answers.rs`;
  `Connection::kept`, and `Asked` for what was asked). Kept by what was asked, to the
  letter: a library sorted another way is another question.
- **Nothing kept is shown without the server being asked again behind it.** The answer
  that comes takes the kept one's place. So nothing says how old an answer may be, and
  none is ever wrong for longer than the server takes to answer. A kept answer shows only
  where nothing is shown yet: a screen that shows something keeps it until the new comes.
- **In memory for the run, and on disk between runs**: under the cache directory, in
  `answers/`, a folder to each user of each server, a file to a question. The file is
  named by a number made of the question and begins with the question, which is compared.
  At 32 MB the ones asked for longest ago go, when the program starts. An answer that
  another version wrote and this one cannot read is as good as none. A page keeps them in
  memory, for as long as it is open.
- **Signing out forgets them**, on disk too. Switching user does not: each has their own.
- **What does not wait for another answer is asked side by side.** A page in two rounds
  (what it is, what it is in and what is like it; then what is in it and what comes
  next), home in two (what one is in the middle of, what comes next, the libraries; then
  what is new in each).
- **What picking a card would show is asked for ahead**, once the selection (keys, a
  controller) or the pointer has rested on the card for half a second: an item's page, or
  the first page of a library, a folder or somebody's. The answer is kept, so the pick
  finds it there. The picture across an item's page is fetched with it. Nothing for a
  card that plays when picked. Not again for the same card within a minute. The card the
  selection is on when a level comes is taken as rested on too.
- **The server's word of a change asks again for what is shown.** It says over its socket
  when the library changed and when what the user has seen did (`LibraryChanged`,
  `UserDataChanged`, as its specification names them): something watched on a telephone,
  a film added. Two seconds after the last such word, the level on show is asked for
  again. Not behind the player: leaving it asks anyway.
- **A level asked for again keeps its cards in their places** until the new ones come for
  them, and loses what the server no longer has with the last page. It used to empty at
  the first page, which put somebody past the hundredth card of a library back on the
  hundredth on every way back from a page; with the server's word asking unasked, that
  would have happened under somebody's hands.

## Not done

- **The start still waits** for the server to say the kept sign-in holds before anything
  shows. Home as it was kept could show meanwhile.
- Pages of a library after the first, searches, and the lists of genres and years are
  asked as before, and not kept. Nor what home's top says of a card between runs.
- Nothing is asked ahead for a card that plays: what a player needs is agreed with the
  server for one playing, and cannot be kept for a later one.
- Of a page asked ahead, the picture across it is fetched and the cards' on it are not.
- **Where something goes on from is what its card says**, and a kept card may be behind
  what another device did until the server's answer is in, a moment later. A screen left
  open was behind in the same way before, and for longer: the server's word of a change
  shortens that now.
- In a run, what is kept in memory is not cut back: a text to each screen looked at.
- A page keeps nothing between two openings of it: a browser's storage for a site is
  small, and holds the sign-in.

## Tried

On 2026-12-26, without a window on the machine it was written on.

- `cargo test`: an answer kept is there for the next run, is not taken for another
  question's or another shape's, and is gone once forgotten; a user's folder is named by
  nothing a server could lead astray with; cards asked for again come over the ones in
  their places; word of a change is heard whatever it says changed.
- Against the disposable server (`answers_are_kept_for_the_next_run_and_forgotten_at_signing_out`
  in `crates/blitfin/src/server.rs`, which says how to run it): home took the server 46 ms
  and what was kept 0.3 ms; a series' page 29 ms, and 0.3 ms from disk in a second
  connection made as a second run is; after signing out no file was left. That server is
  on the same machine, so its times are the least a server takes.
- The page in a browser without a window, against a stand-in that held every answer of
  the server's back by 1.2 seconds. A film's page 0.3 seconds after it was picked: the
  first time the card's name, year and length and nothing else; picked again, all of it
  (rating, genres, the words, who is in it); and another film's, never opened, all of it
  with its picture after the selection had rested on its card for four seconds, and the
  same after the pointer had.
- The page against the server itself: a film marked as played from outside, as another
  device would, had its sign on the card twelve seconds later with nobody touching the
  page, and lost it again after the marks were reset.
- `node web/smoke.mjs` and the live tests of the client, as before.

Not tried: the programs themselves in a window, on any system (the same code as the
page's but for the disk); a server far away; a library of thousands while its server
scans it; a controller by hand.
