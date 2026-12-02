# 0010: Playback negotiation and the device profile

Status: accepted (2026-12-02). Implements plan §5.5 (device profile builder) and the negotiation
part of §6.3. Deviates from §6.3 in one point: there is no separate "direct stream" outcome.

## Context

Before playing, a client posts its device profile to `POST /Items/{itemId}/PlaybackInfo` and the
server answers how each version of the item can be played. The OpenAPI spec gives the shapes but
not the rules, so the rules below come from the server source at tag `v12.4` and from asking a
real 12.4.0 server (`crates/jellyfin/tests/live.rs`).

## Decision

- **Players describe themselves in server-neutral terms.** `domain::PlayerCapabilities` has a
  video and an audio section, each with the formats played as they are (`direct`) and the format
  to convert to (`converted`), plus the subtitle formats the player shows itself. Containers and
  codecs are enums. `jellyfin::profile` is the only place that knows Jellyfin's names for them.
  mpv will report "any" (empty lists); a browser reports what `canPlayType` /
  `MediaSource.isTypeSupported` accept.
- **A bitrate limit is always sent.** With none, the server falls back to a profile default of
  8 Mbit/s (`MediaBrowser.Model/Dlna/DeviceProfile.cs`) and converts everything above it; a
  27 Mbit/s file was refused direct play that way. "No limit" is sent as 1 Gbit/s, in the request
  and in the profile.
- **Two outcomes, not three.** `PlayMethod` is `DirectPlay` or `Transcode`. The plan's middle
  step, direct stream (repackaging without re-encoding), is not something the 12.4 server reports:
  `SupportsDirectStream` is computed from the same expression as `SupportsDirectPlay`
  (`Jellyfin.Api/Helpers/MediaInfoHelper.cs`), and a repackaging arrives as a `TranscodingUrl`
  like any conversion. The server still prefers it by itself: when a codec listed in the
  `converted` format is the source's, that stream is passed through. Seen live: with only the
  container unsupported, the answer's `TranscodeReasons` was `ContainerNotSupported` alone. So the
  plan's order (direct play, then direct stream, then transcode) holds as long as players list
  every codec they can take in `converted`, which the capability docs ask for.
- **Addresses.** Direct play uses `GET /Videos/{itemId}/stream?static=true` (`/Audio/...` for
  music) with `mediaSourceId`, `deviceId`, `playSessionId` and `tag`. The spec lists no security
  requirement for it and the real server serves it without a header, so no token goes into the
  address (plan §5.6). `PlaybackSource.headers` carries the `Authorization` header for players
  that can send one. A conversion is played from the `TranscodingUrl` the server returns; the
  server puts the token into it itself. `PlaybackSource`'s `Debug` output leaves out the query
  string and the headers.
- **Refusals.** `ErrorCode` in the answer maps to `Forbidden` (not allowed), HTTP 429 (rate limit)
  or `NoCompatibleStream` (everything else, including codes this client does not know and an
  answer with nothing playable).

## What the profile says, and where that is read

All from `MediaBrowser.Model/Dlna/StreamBuilder.cs` at `v12.4` unless noted.

- Lists are comma-separated and matched any-to-any, ignoring case. A missing container or codec
  in a direct play profile matches everything (`Extensions/ContainerHelper.cs`).
- Container names are ffprobe's with rewrites: Matroska `mkv`, MPEG-TS `ts`, MP4 and MOV both the
  list `mov,mp4,m4a,3gp,3g2,mj2` (`MediaBrowser.MediaEncoding/Probing/ProbeResultNormalizer.cs`).
- Converted video is asked for as HLS, `Context = Streaming`, with `ts` or `mp4` segments.
- Subtitle profiles are compared with the track's stored codec name, without aliases. Embedded
  tracks therefore use ffprobe's names (`subrip`, `webvtt`, `ass`, `pgssub`, `dvdsub`); external
  ones name the file format the server hands out (`srt`, `vtt`), into which it converts other
  text formats. A track with no matching profile is burned into the picture, which rules out
  direct play.

## Not done yet

- Codec limits (levels, bit depth, HDR kinds, channel counts) as `CodecProfiles`. Added when a
  player reports such limits; the browser player will.
- Items with several versions: the first media source is used.
- Tracks: the answer's audio and subtitle streams are not exposed yet, nor are subtitle delivery
  addresses. They come with track selection.
- Telling a repackaging from a re-encode for the "transcoding" indicator. `TranscodeReasons` in
  the returned address has what is needed.
- Live TV (`LiveStreamId`, `AutoOpenLiveStream`) and a start position for conversions
  (`StartTimeTicks`): HLS playlists cover the whole item, so the player seeks.

## Verified and not verified

- Against a real 12.4.0 server: `mp4`, `mkv`, `ts`, `h264`, `hevc`, `aac`; direct play of both
  test clips; HLS when the codec is not supported or the limit is below the file's bitrate; the
  refusal when a player can take nothing; the direct address serves the file with no credentials
  at all, and the conversion address serves a playlist with the token the server put into it.
- From the source only: the other container and codec names, every subtitle rule (the test media
  has no subtitle tracks), audio-only negotiation. To be exercised when music and subtitle
  selection are built, with test media that has them.
