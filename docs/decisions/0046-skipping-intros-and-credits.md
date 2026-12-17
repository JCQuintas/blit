# 0046: Intros and credits can be skipped, asked or unasked

Status: accepted (2026-12-10). Plan §6.3 ("Media segments: skip intro/credits (button +
optional auto-skip setting)").

## Decision

- **The server is asked what it knows of each item** (`GET /MediaSegments/{itemId}`,
  `Jellyfin::segments`) while its playback is agreed on, and what it says comes to the
  window with the rest (`Located::segments`): intro, credits, recap, preview, commercial,
  as `domain::Segment`. A kind without a name here, or a stretch that ends where it starts,
  is left out. An item plays the same when the server says nothing or fails to answer.
- **While one of them plays, a card offers to skip it**, where the card for what follows
  sits: "Skip intro (enter)", "Skip credits", and so on. A click, `enter`, or accept on a
  controller go to its end. Accept pauses otherwise; while the card shows, start still
  does, and the controller's line says so. Past the end of what plays, what follows comes
  as it would by itself.
- **The card gives way** to an open list, and to the card for what follows: in the last
  seconds both are the same wish, and that one counts down.
- **Skipping unasked is a choice kept by Blitfin** (`skip-segments`), made in the list of
  things to do at the grid (start on a controller): "Skip intros by themselves", or "Ask
  before skipping intros" once that is on; a row says what picking it does, like the others
  there. (Since ADR 0057 the one row says how it is, "Skip intros automatically: off" or
  "on", and stays in view when picked.) The window asks its source as each stretch begins (`Source::skips_unasked`), and
  skips each one once: whoever goes back into one sees it, and gets the card.
- One choice for every kind of stretch, and no word on the screen when one was skipped.

## A stand-in for the plugin

A server knows of segments only through a plugin that finds them, and the test server has
none (it lists no provider of them and answers with an empty list). Installing one means
fetching a third party's code, which nobody here agreed to. So
`spikes/fixtures/segments_proxy.py` stands before the test server, answers that one
question with stretches given on its command line, and passes everything else through,
the video included. It does not carry the socket, so remote control is off in such a run.

## Verification

2026-12-10, macOS.

- The client against a mock server: the answer, made up after the server's OpenAPI
  document (there is nothing to record), comes back in order, without the unknown kind, a
  kind no server has yet, and the stretch of no length. Against the test server: an empty
  list.
- Window tests with the fake player: no card and accept pauses before the intro; in it the
  card shows, accept seeks to its end and the card goes; a click does the same in the
  recap; an open list hides it, and `enter` after closing it skips the credits. Unasked:
  nothing before the intro, a seek as it begins, none after going back into it but the
  card, and the next stretch is skipped again.
- Blitfin through the stand-in, scripted: S02E01 with an intro from 1 s to 12 s shows the
  card (picture) and says `skip="Skip intro"`; `enter` lands at 12 s and plays on;
  `pad:accept` the same and `pad:start` then pauses; converted by the server, `enter`
  lands there too; a recap from 3 s in a movie is offered once it begins. From the grid,
  the first episode of four with credits from 2 s: accept, and the second episode plays.
- Skipping unasked, by controller: the list at home has "Skip intros by themselves";
  accept keeps `1`; S02E01 then is at 16.7 s after six seconds with nothing pressed; the
  list now has "Ask before skipping intros" (picture); accept keeps `0`, and the card is
  back.
- The earlier controller runs of the player go as before.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **No real segments were ever seen**: no plugin, so what a real one sends (and whether a
  12.4.0 server hands it on as the document says) is untried.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `87600f5`).
- A choice per kind of stretch. With one for all, the credits of a movie are skipped
  unasked too, and a scene after them with it.
- Nothing on the screen says that a stretch was skipped unasked, and nothing marks the
  stretches on the seek bar.
- Another client cannot ask for a skip, and Blit, which has no server, has none of this.
