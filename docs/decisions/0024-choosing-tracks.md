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
- **A file starts with the tracks the server picks** (added 2026-12-10). The server knows
  what the user set about languages and subtitles, and names its pick in the answer about
  how to play an item (`DefaultAudioStreamIndex`, `DefaultSubtitleStreamIndex`, each the
  `Index` of one of the `MediaStreams`). For a file played as it is, the Jellyfin client
  turns each into the track's place among the tracks of its kind inside the file, counted
  from 1 (`PlaybackSource::audio_track`, `subtitle_track`), which is how mpv numbers them;
  streams that are files of their own are not counted. Blitfin puts them into the load
  request, and where the server names no subtitle track inside the file it asks for none
  (`SubtitleStart::Off`, mpv's `sid=no`), so that a track the file marks as its default does
  not show against what the user set. A subtitle file the server picked is still switched
  to when it is added. A request that says nothing (`SubtitleStart::PlayersChoice`, what
  Blit sends) leaves it to the player, as before. For a conversion nothing is said: the
  server puts its audio pick into the stream (`AudioStreamIndex` in the address it gives)
  and hands text subtitles out as files, the picked one marked.

  Asked of the test server (12.4.0) for an episode with English and Portuguese audio
  (streams 1 and 2, the first the file's default) and subtitles (3 and 4, neither marked):

  | The user's settings | Audio | Subtitles |
  |---|---|---|
  | as the server makes a user (mode Default) | 1 | absent |
  | audio language por, "play default audio track" off | 2 | absent |
  | audio language por, "play default audio track" on | 1 | absent |
  | subtitle mode Always, language por | 1 | 4 |
  | subtitle mode Always, no language | 1 | 3 |
  | subtitle mode Smart, language por | 1 | 4 |
  | subtitle mode None, or OnlyForced | 1 | absent |
- **The server is told which tracks are on** (added 2026-12-10), so that it can hand the
  choice back: a user's "remember audio selections" and "remember subtitle selections",
  which a server has on unless told otherwise. A playback report says the audio and the
  subtitle track that are on (`player::reporting::Report`), and a change of either is
  reported at once, as a pause is. The Jellyfin client keeps the server's number for each
  track the player finds, in the player's order of them
  (`PlaybackSource::audio_streams`, `subtitle_streams`: those inside the file, then the
  subtitle files; for a conversion the one audio stream it has, and the files), and Blitfin
  sends the numbers with the reports of start and progress (`AudioStreamIndex`,
  `SubtitleStreamIndex`, -1 for no subtitles).

  Asked of the test server (12.4.0): the numbers are kept for that item from a report of
  progress (one of start alone is not enough), -1 comes back as -1, and they then are the
  server's pick for that item, before the user's language settings. A later report without
  numbers does not clear them, nor does marking the item unplayed; with remembering switched
  off, a report of progress does. Nothing passes to the next episode.
- **A choice made by hand holds for what follows in the queue** (added 2026-12-10; the
  plan's "per-series remembered choices", §6.3). The server keeps a choice for the item it
  was made on only, so the playback session carries it: a track picked (by key, from a
  list, or by another client) is remembered by its language, "none" as none, and when the
  next item of the queue is open the session switches to the first track in that language,
  or to none. It does so over what the source asked the item to start with, since the
  choice is the newer word. Subtitle files are switched to by the same rule as they are
  added. A language the next item does not have leaves it as the source has it; a track
  that says no language is not carried; setting another queue forgets all of it. It is the
  session's doing, so Blit carries a choice from file to file too.

## Verified

- A choice carried on (2026-12-10). Tests: which track a wish asks for, and that it asks
  for nothing where it holds already or cannot; which subtitle file is switched to; with
  the fake player and three items, audio and subtitles picked on the first are asked for by
  language on the second, whose tracks come in another order, "none" is asked for on the
  third, and a new queue asks for nothing. Blitfin with real mpv on macOS, S02E01 found by
  a search, the server's settings as it makes a user unless said:

  | Run | S02E02 plays with |
  |---|---|
  | `a` (por), `s` (eng), then `n` | por, eng |
  | the same choices, S02E01 left to run out | por, eng |
  | nothing chosen, `n` | eng, none: the server's pick |
  | the server set to por subtitles always; `s` to none, then `n` | eng, none |

  And on the long clip, `s` to the Portuguese file and then `q`: the item is located again
  and the Portuguese file is on.

- Telling the server (2026-12-10). Tests: a report names the tracks that are on, a change
  is reported once and at once, the end names them too; the bodies sent carry the numbers;
  which number a player's track is, with files numbered before what is inside, none as -1,
  and nothing said for a track nobody agreed on. Blitfin with real mpv on macOS, the server's
  pick asked after each run (audio, subtitles; S02E01 starts at 1 and none, the long clip
  at 3 and 0):

  | Run | Plays | The server's pick after |
  |---|---|---|
  | S02E01, `a` and `s` | por, eng | 2, 3 |
  | S02E01 again, nothing pressed | por, eng from the start | 2, 3 |
  | S02E01, `s` `s` | por, none | 2, -1 |
  | S02E01 again, nothing pressed | por, none from the start | 2, -1 |
  | the long clip, `s` | the Portuguese file | 3, 1 |
  | the long clip again, nothing pressed | the Portuguese file from the start | 3, 1 |
  | S02E01 converted (100 kbps), `s` | the stream's one audio, the English file | 2, 3 |

- The server's pick (2026-12-10). Tests: from a recording made for a user who prefers
  Portuguese, the second audio and the second subtitle track; none where the server names
  none; nothing said for a conversion; for the clip with subtitle files, numbered before
  what is inside it, still the first audio track. Real mpv: a request's `Off` shows no
  subtitles on a file that would show its own, `Track` shows that one, and neither stays
  for the next file. Blitfin with real mpv on macOS, the user's settings changed on the
  test server between runs:

  | Settings, item | Audio | Subtitles |
  |---|---|---|
  | as made, S02E01 | eng | none |
  | audio por, subtitles Always por, S02E01 | por | por ("Linha 5" in the picture) |
  | subtitles Always, S02E01 | eng | eng |
  | subtitles Smart por, S02E01 | eng | por |
  | subtitles None, S02E01 | eng | none |
  | as made, the long clip | its one | the English file, as before |
  | subtitles None, the long clip | its one | none |
  | por and Always por: S01E02 left to run into S02E01 | por | por |
  | the same: S02E01, then `n` | por | por, on S02E02 |
  | the same: S02E01, then `s` and `a` | eng | none |
  | the same: S02E01 converted (100 kbps) | the one in the stream | the Portuguese file |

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
  which is not built (it is since, for the audio: ADR 0042). Nor are burned-in subtitles (they are since ADR 0049). (Remembering a choice per series came
  with ADR 0041.)
- **A choice is carried within a queue only** by the session. (In Blitfin a series now
  keeps it besides, so an episode picked from the grid later starts with it: ADR 0041.) The next item starts as the source asked and is switched a moment
  later, which for audio may be heard; not measured. Languages are compared as written
  ("eng" is not "en").
- What the server picked by itself is reported like a choice, so it is kept for the item
  too, and a later change of the user's language settings does not reach an item already
  played. Not tried with remembering switched off, where the server should keep nothing.
- A subtitle file that could not be added makes the ones after it one track earlier than
  their numbers are taken for.
- The server's pick was not tried on a file whose own default is another subtitle track
  (through Blitfin; the player test has one), nor on containers other than Matroska and
  MP4, nor that a conversion's audio is the picked one by ear: the address says so.
- An item ending while one of its subtitle files is still being fetched: mpv is expected to
  give the fetch up, and how it went is then ignored. Not tried.
- The lists were opened only in tests; a scripted run has no way to click.
- Subtitles jump up and down as the controls come and go; nothing eases the move. Whether
  picture-based subtitles (PGS, VobSub) move too was not tried.
- No choice of video track, no delay or size settings for subtitles.
- Through Blitfin, picking from the lists by click was tried only for subtitle files. The
  keys and the subtitle files were run on Linux since, and so were the server's pick, telling
  the server, and a choice carried to the next episode (`docs/linux-runs.md`).
