# 0032: Choosing the quality

Status: accepted (2026-12-10). The "user-selectable max bitrate/quality" of plan §6.3. Until
now the limit could only be given when starting Blitfin (`--max-bitrate`, ADR 0014).

## Decision

- **A source says which qualities it delivers in, and takes a choice**
  (`app::Source::qualities` and `set_quality`, both with a default of "nothing to choose").
  The player window knows nothing of bits per second: it shows the names it is given and
  says which one was picked.
- **The control bar gets a button for it where there is a choice**, opening a list like the
  ones for tracks, with a check on what is in use. `q` goes to the next one down, around to
  the best after the last. Blit has neither: a file comes as it is.
- **Changing it locates what is playing again**: the window asks the session to play the
  current entry of the queue anew (`PlaybackCommand::PlayItem`), which asks the source, and
  starts what comes back where playback was (`LoadRequest::start`). What follows in the queue
  is located anew as well, having been handed to the player in the old quality.
  - Only the answer to the last asking is used, in the window and in Blitfin's record of what
    the server said. Several presses in a row ask several times, and the answers may come in
    any order.
  - A change made before the last one took hold starts from where that one was to start, not
    from the beginning, which is where a player that is still loading says it is.
- **To the server it is one playback stopped and another started**, as the reports already
  work out by themselves from the session's state (`player::reporting`): the stop goes with
  the old playback's name, so the server ends its conversion, and the start with the new one.
  The window used to forget which item an entry of the queue was once it had stopped, so the
  start of the same entry was never told; it keeps that now.
- **Blitfin offers a ladder of limits**: Original, 20, 8, 4, 2 and 1 Mbps, and the limit from
  the command line in its place if it is not one of these. The limit is the connection's:
  what is picked while one thing plays holds for whatever is played next, until the program
  ends. Whether the server then converts is the server's decision; the line at the top says
  what it did ("as it is", "converted by the server").

- **Blitfin keeps the choice for the next run** (added 2026-12-10): a limit that is picked
  goes to the settings (`max-bitrate`, in bits per second, 0 for none), written off the UI
  thread and waited for when the program ends. The next run starts with it. A limit on the
  command line holds for its run and is not written down; a pick during that run is. It is
  one choice for the installation, whoever signs in and to whichever server.

## Verified

- Tests: in GPUI's test window with the fake player and a source of three qualities, the list
  opens on its button, a row tells the source and closes the list, the player is given the
  item again a minute in, where it was, and the source is told start, stop, start; `q q`
  pressed together ends two further on with the item loaded once, still from where it was. A
  source without qualities has no button. The ladder with and without a limit of one's own.
- Blitfin with real mpv on macOS against the test server, on the 1080p clip (one minute,
  about 7.8 Mbps), keys pressed halfway through the run:

| Run | Keys | Quality | Delivered | Position at the end |
|---|---|---|---|---|
| 6 s | none | Original | as it is | 5.73 s |
| 10 s | `q` | 20 Mbps | as it is | 9.87 s |
| 14 s | `q q` | 8 Mbps | as it is | 12.57 s |
| 14 s | `q` five times | 1 Mbps | converted | 12.56 s |
| 12 s, `--max-bitrate 2500000` | `q` | 2 Mbps | converted | 9.59 s |

  So playback went on from where it was each time, about a second and a half later when the
  server had to start converting.

- Kept between runs (2026-12-10), on the same clip, macOS: after `q q` the settings say
  8000000 and a run with nothing pressed plays at "8 Mbps"; with `--max-bitrate 1000000` a
  run plays at "1 Mbps" (converted) and the settings still say 8000000, as does the run
  after it; four more `q` put "Original" back, 0 in the settings, and the next run is
  "Original". Tested: what is read back from the settings, with nonsense being no limit.

## Not done, not verified

- The choice kept is one for everything: not per server, not per kind of connection.
- **One ladder for everything**: rows above the item's own bitrate change nothing, and the
  list does not say what the item's own is, nor a resolution.
- No "automatic" that follows the connection's speed.
- The list was opened only in tests; a scripted run has no way to click.
- That the server ends the old conversion when told of the stop was not looked at on the
  server; its log was not read.
- A change while paused, and one while the server refuses (no conversion possible), were not
  tried by hand.
- Run on Linux as well (`docs/linux-runs.md`), with the same outcome.
