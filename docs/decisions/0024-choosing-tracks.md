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
  What is on is what the player reports back. Until it does, the session takes the choice as
  made (changed 2026-12-10): two presses of `s` faster than the player answered both started
  from what was on before, and the second repeated the first.
- The scripted check prints the audio track and the subtitles that are on.
- **Subtitles keep clear of the control bar** (added 2026-12-10). The window tells the player
  how much of the picture's bottom its controls cover, as a fraction of the height, whenever
  that changes (`Player::set_covered_bottom`, through the session but not as a playback
  command: it is about where things are drawn). mpv moves its subtitles up by that much
  (`sub-pos`), never past the middle. Seen with real mpv on macOS: the line sits just above
  the bar. Tested with the fake player: told when the controls show, told zero when they go.
- **Subtitles that are files of their own come along** (added 2026-12-10). When the server
  says how to play an item it lists the subtitles and how each reaches the player. The ones
  it hands out as files (`DeliveryMethod: External`, which it says of the formats the player
  claimed to take as files) come back in `jellyfin::PlaybackSource::subtitles`, travel in
  `LoadRequest::external_subtitles`, and the playback session adds each to the player once
  the item is open (`Player::add_external_subtitle`); the next item's when its turn comes,
  not when it is handed over ahead of time. They are tracks like the others from then on,
  called what the server calls them.
  - **The address is used without its query.** The server writes the access token into it.
    The spec lists no security requirement for
    `GET /Videos/{..}/{..}/Subtitles/{..}/{..}/Stream.{format}`, and the 12.4.0 server hands
    the file out to whoever asks, so the token stays out of what mpv is given and may log.
  - **The one the server picks starts switched on** (`DefaultSubtitleStreamIndex`, its
    reading of what the user set about subtitles). With the server's mode "Default", which a
    new user has, a subtitle file is always picked: that is what the server's own client
    shows too.
  - **mpv is not waited on, and gets one file at a time.** It fetches a file before it has
    added it, and the call comes from the UI thread, so the command is sent without waiting
    (`mpv_command_async`). mpv runs such commands side by side, and the tracks came in
    whichever order the files arrived (seen: `s` once went to Portuguese in some runs and to
    none in others), so the next file is sent when the one before is done. What was still
    waiting when the item ends is dropped. A file that cannot be added is said as a problem
    and playback goes on.
  - A player that claims no subtitle formats gets no direct play for such an item: the
    server would draw its pick into the picture, which is a conversion. The live test says so.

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
- Subtitle files (2026-12-10). Tests: the client keeps the files among a recorded answer's
  streams, without the token, and marks the server's pick; the session hands a player the
  item without them, adds them when it is open and the next item's only then; real mpv adds
  four at once in the order asked, switches to the one meant to be on, and says so when a
  file is not there without ending playback. Against the server: both files listed, fetched
  with nothing but the address, each with its own words. Blitfin with real mpv on macOS, on
  the long clip (two files, English and Portuguese, a line every ten seconds):

| Keys | Subtitles on | In the picture |
|---|---|---|
| none | `English - SUBRIP - External (eng)` | "Second 90", above the bar |
| `s` | `Portuguese - SUBRIP - External (por)`, six runs of six | "Segundo 90" |
| `s`, a second later `s` | none | |
| and `s` again | English | |

  An episode, which has no such files, plays as before with no problem said.

## Not done, not verified

- **Only what the file carries and what comes as files beside it.** When the server converts,
  it sends one audio track; choosing then means asking the server again with the choice,
  which is not built. Nor are burned-in subtitles, or remembering a choice per series.
- **The server's pick is followed only among subtitle files.** Among the tracks inside a file
  mpv chooses by its own rules, so a user who told the server "no subtitles" may still get a
  file's default track. What is chosen is not told to the server either (the reports carry no
  subtitle index).
- An item ending while one of its subtitle files is still being fetched: mpv is expected to
  give the fetch up, and how it went is then ignored. Not tried.
- The lists were opened only in tests; a scripted run has no way to click.
- Subtitles jump up and down as the controls come and go; nothing eases the move. Whether
  picture-based subtitles (PGS, VobSub) move too was not tried.
- No choice of video track, no delay or size settings for subtitles.
- Through Blitfin only subtitle files were tried (its test files have one audio track and no
  subtitles inside). The keys were run on Linux since (`docs/linux-runs.md`); the subtitle
  files were not.
