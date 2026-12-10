# 0024: Choosing audio tracks and subtitles

Status: accepted (2026-12-04). The first part of "audio/subtitle track selection" in plan §6.3:
what the file itself carries.

## Decision

- **The player's control bar offers what there is to choose** (`crates/app/src/window.rs`,
  `tracks.rs`): a button for audio tracks when the file has more than one, a button for
  subtitles when it has any. Each opens a list above the bar, one row a track, with a row for
  "None" among subtitles and a check on what is on. A row picks its track and closes the list;
  so do the button again, escape, and a click beside it, without touching playback.
- **Keys**: `a` goes to the next audio track, around to the first; `s` goes through the
  subtitles and through having none.
- **A track is called by its title and language**, whichever it has, or by its place among its
  kind.
- **Picking is a command like any other** (`PlaybackCommand::SelectTrack` into the session).
  What is on is what the player reports back, not what was asked for.
- The scripted check prints the audio track and the subtitles that are on.
- **Subtitles keep clear of the control bar** (added 2026-12-10). The window tells the player
  how much of the picture's bottom its controls cover, as a fraction of the height, whenever
  that changes (`Player::set_covered_bottom`, through the session but not as a playback
  command: it is about where things are drawn). mpv moves its subtitles up by that much
  (`sub-pos`), never past the middle. Seen with real mpv on macOS: the line sits just above
  the bar. Tested with the fake player: told when the controls show, told zero when they go.

## Verified

- Tests: the labels; the order the keys go through, including a single subtitle track and
  nothing to choose from; in GPUI's test window with the fake player, the buttons appear only
  when there is a choice, the keys send the right selections and go on from what the player
  reports, and the lists open, close in each of the four ways, and pick.
- Blit with real mpv on macOS, on a 20 s file with two audio tracks and one set of subtitles:

| Keys | Result |
|---|---|
| none | `Tone A (eng)`, no subtitles |
| `a s` | `Tone B (por)`, subtitles `eng`; the line of subtitles is drawn in the picture |
| `a a s s` | back to `Tone A (eng)` and no subtitles |

## Not done, not verified

- **Only what the file carries, played as it is.** When the server converts, it sends one audio
  track and no separate subtitles; choosing then means asking the server again with the
  choice, which is not built. Nor are subtitles the server offers as separate files, burned-in
  subtitles, or remembering a choice per series.
- The lists were opened only in tests; a scripted run has no way to click.
- Subtitles jump up and down as the controls come and go; nothing eases the move. Whether
  picture-based subtitles (PGS, VobSub) move too was not tried.
- No choice of video track, no delay or size settings for subtitles.
- Not run through Blitfin (its test files have one audio track and no subtitles). The keys
  were run on Linux since (`docs/linux-runs.md`).
