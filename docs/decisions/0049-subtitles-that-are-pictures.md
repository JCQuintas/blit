# 0049: Subtitles that are pictures, when the server converts

Status: accepted (2026-12-11). What ADRs 0024, 0042 and 0043 left open: subtitles that are
pictures, as discs have them, showed only in a file played as it is. Converted, they were
not offered at all.

## What the server does with them

Asked of the test server (12.4.0), with an episode that has such subtitles of both kinds:

- A file played as it is has them inside, and the player draws them (`Embed`).
- A conversion cannot carry them. For a player that says it takes **those of a Blu-ray disc**
  as a file (`pgssub`, `External`), the server hands them over beside the conversion, as the
  file a disc has them in (`Stream.pgssub`, which starts with `PG`). Jellyfin's own web
  client gets them so.
- For a player that does not say so, and for **those of a DVD** as things are here, the
  server can only draw them into the picture (`Encode`, no address): another conversion,
  asked for with `PlaybackInfoDto.SubtitleStreamIndex` and `MediaSourceId`. The number
  alone is passed over, as for audio (ADR 0042). With the media source named, the
  conversion's address carries `SubtitleStreamIndex` and `SubtitleMethod=Encode` and the
  answer says they are on. Asked for with subtitles that come as a file, that file is on
  and nothing is in the address; with `-1`, none.
- It offers those of a DVD as a file too, when asked (`Stream.dvdsub`, a small Matroska
  file with the stream in it). Not taken yet: see below.

## Decision

- **What the player can draw, it draws.** The player for the desktop now says it takes the
  subtitles of a Blu-ray disc as a file. Beside a conversion they are one more subtitle
  track of the player's: switched at once, sharp whatever the conversion's quality, and
  moved above the controls like any other.
- **What only the server can draw, the source of what plays offers.** `Source::drawn` says
  which subtitles an item can be had with in its picture and which are in it,
  `Source::set_drawn` picks some. They are rows of the same list, after the player's own,
  and say "(in the picture)". The same key (`s`) goes through none, the player's and the
  source's; the same list (`shift-s`, the button, the controller's button for it). Nothing
  new to learn or to bind.
- **A pick has the item located again**, and playback goes on from where it was, as for the
  audio of a conversion. Picking subtitles of the player's, or none, while some are in the
  picture does so too: they go away only with another picture.
- **Subtitles picked in the player are kept for the item while it plays**, by the server's
  number, as audio is since ADR 0042: whatever has it located again is asked for with
  them. A conversion starts with no track of the player's on but the file that says it is
  (before, that was left to the player, which had the track of the last load on again).
- **The session's wish follows** (ADR 0024). Picking subtitles the source draws makes their
  language what is wished for (`PlaybackSession::wish`): what was picked by hand before is
  not gone back to beside them after the load, and an item after this one that has a track
  in that language starts with it.
- **A pick counts for the series** (ADR 0041), by its language. An episode that comes
  converted when a language was picked which it has only in pictures the server must draw
  is asked for a second time, with those. Where the server draws some in by itself and the
  series says none, or a language that comes as a file, it is asked for again without.
- **The server is told** their number while they are in the picture, and remembers it for
  the item as it does any other: the next time, a conversion comes with them in it and a
  file played as it is starts with that track.
- **Another client's request** for them by number (ADR 0043) is the same pick.
- The client crate: `PlaybackSource::drawn_choices` and `drawn`; `Wanted` (media source,
  audio, subtitles) is what `Jellyfin::playback_source_with` takes, and `StreamChoice`
  replaces `AudioChoice`.
- Test media: `spikes/fixtures/make_pgs.py` writes such subtitles by hand, since ffmpeg
  makes none from text: a white bar near the bottom with as many yellow squares as the
  caption's number, at 0, 5, 10 and 15 seconds for four seconds each. The last episode of
  the second season has them as a Blu-ray disc does (French) and, converted from those by
  ffmpeg, as a DVD does (German).

## Why not

- Drawing in everything the server can: a file beside the conversion costs no new
  conversion, is switched at once and is not blurred by a low quality.
- Drawing in subtitles of text: they come as files already.
- Leaving it to the server's memory of the item: it holds only after a report of progress,
  and says nothing while the pick is made.

## Verification

2026-12-11, macOS, against the test server (12.4.0), the episode under a limit of 100 000
bits a second (`k-max-bitrate`), which makes the server convert it. Before each run the
server was made to forget what the episode was last played with.

| Check | Result |
|---|---|
| test against recorded answers | a conversion says which subtitles can only be drawn in, with a name; asked for with them, the server is sent their number and the media source, and they are said to be in it; played as it is, none are the server's |
| test against the server | as it is, all four are inside; converted, three come as files, the third starting with `PG`, and those of a DVD are the server's to draw; asked for with them, the address says so and the conversion starts; asked for with a file's, that file is on; with none, none; as it is, the file starts with that track |
| test of the player's window | a list with none and the source's where the player has no subtitles; a row picks, the list closes, the item is located again from where it was; the key goes through none, the player's, the source's; asked for by number from outside, each way |
| test of the session | subtitles picked by hand come back after a load; not once something else was wished for by language, or without one |
| test of Blitfin's part | when an episode is asked for again, and with what; the rows and which is on; what the server is told |
| the French ones from the list (fourth row) | on, as a track of the player's; in a picture: three squares at 11 s, sharp, above the controls |
| the German ones from the list (fifth row), by keys and by controller | "German - DVDSUB (in the picture)"; playback goes on; in a picture: four squares at 15 s, in the converted picture; kept for the series |
| those, then none; then the English ones of text | none; "English - SUBRIP", its line in a picture and no squares |
| Portuguese text on, then the German ones | only the German ones (a picture); the Portuguese line is gone |
| the key, three, four and five times | French, German in the picture, none |
| kept for the series, the episode converted again | starts with them in the picture |
| the same, played as it is | starts with the German track, the player's to draw |
| in the picture, then the quality lifted (`q`) | plays as it is, the German track on |
| the server told that the episode last played with them | converted: in the picture from the start; as it is: that track; "none" kept for the series: none |
| in the picture, then paused | the server says their number when asked what it would start the episode with |
| another client asks for them by number, then for the French ones, then for none | each followed |

The marks these runs left on the server were put back, the kept line removed and the limit
set back to none.

Found on the way:

- With the German ones written as ffmpeg does by itself, without an end to each caption,
  the file said it was forty-nine days long, the server believed it, and every conversion
  of it took six seconds to start. `make-media.sh` now has ffmpeg end each caption
  (`-fix_sub_duration`).
- The server goes back to the subtitles an item was last played with. A scripted run that
  looks at which are on has to start from an item marked unwatched, which makes it forget.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Subtitles of a DVD as a file beside a conversion.** The server offers them so. Whether
  the player reads what it hands over was not tried; they are drawn in meanwhile, which
  also keeps the test media's one case of that. Other kinds the player has no name for
  (those of broadcasts, say) are drawn in as well, and were not tried.
- No disc's own subtitles were played, only the ones written for the test: full-size
  pictures, colours, fades and forced captions were not seen.
- Those in the picture sit where the disc put them, under the controls when these show.
  The player moves only what it draws itself.
- Each pick of them is a new conversion on the server, and takes a moment.
- By language alone for a series, as ever: of two in one language it is the first.
- In a list of things that are of no series, a language picked by hand in one item and
  subtitles the server draws in by its own memory in the next could both be on.
- The web player draws nothing itself yet: there, all of this is the server's.
- On Linux since (2026-12-11, `docs/linux-runs.md`): five of these runs, with pictures.
