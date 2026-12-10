# 0041: A series keeps the tracks that were picked for it

Status: accepted (2026-12-10). The "per-series remembered choices" of plan §6.3, as far as
ADR 0024 left it: a choice of audio or subtitles held for what followed in the queue, and
an episode picked from the grid later started as the server picks.

## Decision

- **What somebody picks while an episode plays is kept for its series**: the language of
  the audio, and of the subtitles, or that there are to be none. For that user, on this
  machine, across runs. Movies and whatever else is of no series keep nothing here; the
  server keeps a choice for the one item by itself (ADR 0024).
- **An episode of that series played as it is starts with it**: the first audio track that
  says that language, the first subtitles that do, inside the file or as a file beside it,
  or no subtitles. It starts so, with nothing switched after it opened. A language the
  episode does not have leaves the server's pick for it standing.
- **Only a pick counts**: the player's window tells the source of what plays when a track
  is asked for, by key, from a list, with a controller, or by another client
  (`Source::picked`). What the player starts with by itself is nobody's pick.
- **Kept as lines of text** under the settings (`k-series-tracks`): the user's id, the
  series', the audio, the subtitles. Two hundred series at most, the ones longest ago
  going first. A language is kept in lower case if it is a word of letters, digits and
  hyphens; a track that says no language is not kept, since there is nothing to know it by
  in the next episode.
- **The client crate now says what language each stream is in**
  (`PlaybackSource::audio_languages`, `subtitle_languages`, from `MediaStreams[].Language`
  of the server's answer), in the player's order of the tracks.

## Why not

- Leaving it to the server: asked before (ADR 0024), it keeps a choice for the item it was
  made on, and nothing passes to the next episode. Jellyfin's own web client carries it
  itself too.
- Keeping the number of the track: the next episode may have its tracks in another order,
  or more of them.
- Keeping it on the server, to have it on every machine: there is no place for it there
  that another client would not trip over.

## Verification

2026-12-10, macOS, against the test server (12.4.0): the second season of "Spike Show" has
English and Portuguese audio and subtitles inside.

| Check | Result |
|---|---|
| tests of what is kept | read back for that user and series alone; picked again, one line and the others as they were; two hundred at most, the latest stay; what cannot stand in a line is not kept, and a line written by hand is read as far as it makes sense |
| test of starting with it | nothing picked: the server's pick; a language picked: that audio track and those subtitles, however the file writes the language; subtitles beside the file: no track inside and that file on; none picked: none; a language the episode does not have: as the server picks |
| test of the player's window | the source is told of a track picked by key and of one asked for from elsewhere, not of what the player starts with, nor of a track that is not there |
| tests against recorded answers | the languages come in the order of the tracks, for a file played as it is and for a conversion |
| S02E01, nothing kept | English audio, no subtitles: the server's pick |
| S02E01, `a` | Portuguese audio; kept |
| S02E02 after that | starts with Portuguese audio |
| a movie after that | as the server picks |
| the kept line removed, S02E02 | English again: the server alone does not carry it |
| S02E01 by controller: the audio list, down, accept; the subtitles' list, down, accept | Portuguese audio, English subtitles; kept |
| S02E02 after that | starts with both |
| S02E02, the subtitles' list, the row for none | no subtitles; kept as none |
| S02E01 after that | starts without subtitles, the audio still Portuguese |

The marks these runs left on the server were put back, and the kept line removed.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **A conversion keeps the server's pick.** When the server converts, it sends one audio
  track; starting it with what was picked means asking the server with the stream's number,
  which is not built (ADR 0024 says the same of choosing at all). (Built since, for the
  audio: ADR 0042. The subtitles of a conversion are still the server's.)
- By language alone: of two tracks in one language, as with a commentary, it is the first.
- Languages are compared as the file writes them, without regard to case: "eng" is not "en".
- Kept on this machine only. Another machine, or the same user in another client, knows
  nothing of it.
- Subtitle files beside an episode were tried in the test only; the second season has its
  subtitles inside.
- Run on Linux since, under sway (`docs/linux-runs.md`, at `8b13616`). Nobody listened: that the audio
  was Portuguese is what the player said.
