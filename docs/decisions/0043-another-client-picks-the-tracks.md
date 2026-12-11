# 0043: Another client picks the audio and the subtitles

Status: accepted (2026-12-10). Plan §6.4. ADR 0022 let another client play, pause, seek and
set the volume; asked for another audio stream or other subtitles, Blitfin did nothing, and
did not say it could.

## Decision

- **Two more general commands are taken and announced**: `SetAudioStreamIndex` and
  `SetSubtitleStreamIndex`, each with the server's number for a stream in
  `Arguments.Index`, as text or as a number; -1 for the subtitles is none
  (`RemoteCommand::SetAudioStream`, `SetSubtitleStream`). A number that is not whole, below
  -1 or absurdly large reads as nothing.
- **The source of what plays says what its number is.** The player's window knows tracks as
  the player counts them, the server knows streams by numbers of its own, and only the
  source knows both (`Source::numbered`): a track of the player's, or one of the audio
  streams the source delivers by itself (ADR 0042). The window is asked with
  `Request::Track(kind, number)` and does the rest: the same command a key would give, or
  the item located again with that audio. A number the source does not know asks for
  nothing.
- **It counts as a pick** like one made in the window: kept for the series (ADR 0041), told
  to the server with the next report.
- **What a series keeps holds for a conversion's subtitles too.** They come as files beside
  it, and which of them is on, or that none is, is now set from what was kept, as for a
  file played as it is. Found while trying this: a converted episode came with the
  subtitles the server remembered for it, though "none" was kept for its series.

## Verification

2026-12-10, macOS, against the test server (12.4.0).

| Check | Result |
|---|---|
| test of reading | both commands with the number as text and as a number; -1, a word, a fraction and a number out of range |
| test against the server | it lists both among the nine commands of the session; sent by another client over HTTP, both arrive on the socket and read as asked |
| test of the player's window | asked by number: a track of the player's is switched to, no number is no subtitles, an unknown number asks nothing, the source's own audio is delivered anew |
| test of Blitfin's part | the server's numbers to the player's tracks and back; for a conversion's audio, to the streams it can be asked for with |
| S02E01 as it is, a script as the other client: audio 2, subtitles 4 | Portuguese audio, Portuguese subtitles; kept for the series |
| S02E02 after that: subtitles -1 | starts in Portuguese; no subtitles; kept |
| S02E01 converted: audio 1 | English, still converted |
| S02E02 converted: audio 2, then 7 | Portuguese; 7 changes nothing |
| S02E01 converted, nothing kept | no subtitles |
| S02E01 converted, by controller: the subtitles' list, down, accept | English subtitles; kept |
| S02E02 converted after that | starts with English subtitles |
| S02E02 converted: the list, the row for none | none; kept |
| S02E01 converted after that, the server remembering English for it | none |

The marks these runs left on the server were put back, the kept line removed and the
limit set back to none.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- No real client of Jellyfin's was the other one: a script sent what its web client sends.
- Picture subtitles of a conversion (burned in) are not built, and the test media has none.
  (Both since ADR 0049.)
- Run on Linux since, under sway (`docs/linux-runs.md`, at `8b13616`).
