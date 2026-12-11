# 0042: Choosing the audio of a conversion

Status: accepted (2026-12-10). What ADR 0024 and ADR 0041 left open: when the server
converts, what it sends has one audio track in it, so there was nothing to choose among, and
what somebody picked for a series did not reach a converted episode.

## Decision

- **Where the player has no choice, the source of what plays offers one.** `Source::audio`
  says what audio an item can be had with and which is in use, `Source::set_audio` picks
  one. The player's window turns to them when what plays has fewer than two audio tracks
  inside and the source offers two or more; with two inside, the choice is the player's as
  before. The same key (`a`), the same list (`shift-a`, the button, the controller's
  button for it) and the same rows: nothing new to learn or to bind.
- **A pick has the item located again**, and playback goes on from where it was, as after a
  change of quality (ADR 0032). There is no switching inside a conversion: another audio is
  another conversion.
- **Blitfin asks the server with the stream's number and the media source it is of**
  (`PlaybackInfoDto.AudioStreamIndex` and `MediaSourceId`). Asked of the test server
  (12.4.0): the number alone is passed over, and the answer is as if nothing was asked;
  with the media source named, the conversion's address carries that stream and the audio
  in it is that one. A file played as it is, asked for the same way, starts with that
  track.
- **The rows say what the server calls each stream** (`DisplayTitle`: its words for the
  language, the format and the channels), since the player never saw the others.
- **A pick counts for the series as any other does** (ADR 0041), by its language. And an
  episode of a series somebody picked a language for, when it comes converted with another
  language in it, is asked for a second time with the first stream in that language. One
  question otherwise.
- **A track picked in the player is kept for the item while it plays**, by the server's
  number, so that a conversion of it later, as after the quality is turned down, is asked
  for with the same audio.
- The client crate: `PlaybackSource::audio_choices` (every audio stream of the item,
  whatever plays), `AudioChoice` (media source, number, name, language) and
  `Jellyfin::playback_source_with`.

## Why not

- Having the server put every audio stream into the conversion: it makes conversions with
  one.
- Leaving it to the server's memory of the item (ADR 0024): it holds for that item only,
  and only after a report of progress.

## Verification

2026-12-10, macOS, against the test server (12.4.0). The episodes of the second season of
"Spike Show" take about 140 000 bits a second; a limit of 100 000 kept in the settings
(`k-max-bitrate`) makes the server convert them. Their English audio is a tone of 400 or
500 Hz, their Portuguese one of 900 Hz.

| Check | Result |
|---|---|
| test against recorded answers | a conversion says every audio stream of the item, with a name; asked for with one, the server is sent its number and its media source |
| test against the server | under a limit the episode is converted with one audio stream and says both; asked for with either, that one is in it and in the conversion's address; as it is, the file has both and starts with the one asked for |
| test of the player's window | the list is the source's where what plays has one audio track; a click on a row picks it, the list closes, the item is located again from where it was; the key goes to the next and round; with two tracks inside, the key is the player's again |
| test of Blitfin's part | asked again only for a conversion, only for a language it has, and not when the one in it is in that language already; the rows for a conversion, the one in it on, or the one asked for since; none for a file played as it is |
| the pitch of the server's conversion, read with ffmpeg outside the program | nothing asked: 400 Hz (E01); stream 2: 900 Hz; E02 stream 1: 500 Hz; stream 2: 900 Hz |
| S02E01 converted, nothing kept | "English - AAC - Mono - Default" |
| S02E01 converted, `a` | "Portuguese - AAC - Mono", playback goes on; kept for the series |
| S02E02 converted after that | starts in Portuguese |
| S02E01 converted again | Portuguese |
| S02E02 as it is after that | Portuguese |
| S02E02 converted, by controller: the audio list, up, accept | English; kept |
| the open list, in a picture | both rows, the check by the one in use, the controller's legend |
| S02E01 converted, `q` to the original | plays as it is, in English as kept |

The marks these runs left on the server were put back, the kept line removed and the
limit set back to none.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Subtitles of a conversion** are as before: those the server hands over as files beside
  it. Burned-in subtitles are not built (they are since ADR 0049). (What a series keeps of them holds for a
  conversion since ADR 0043.)
- A track picked in the player and the quality then turned down far enough to convert: not
  tried in a run, since no step of the quality list is below what the test clips take.
- By language alone for a series: of two streams in one language it is the first.
- Each pick is a new conversion on the server; the one before ends with the report that
  its playback stopped.
- Another client asking for another audio stream is not acted on, converted or not.
  (It is since ADR 0043.)
- In the program nobody listened: that it was Portuguese is what the server said it sent.
  The pitch was measured of what the server sends, asked the same way from a script.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `8b13616`).
