//! Playback negotiation: the server is told what the player can take and answers how to play.

use crate::{
    Error, Jellyfin, Result,
    items::parse_id,
    profile::{Limit, device_profile},
};
use domain::{ItemId, MediaKind, PlayerCapabilities};
use jellyfin_api::types;
use std::fmt;
use url::Url;

/// How the media reaches the player. Shown to the user, and reported back to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMethod {
    /// The file as it is.
    DirectPlay,
    /// Through the server's converter. That includes a mere repackaging with video and audio
    /// passed through: the 12.4 server does not tell the two apart in its answer.
    Transcode,
}

/// Where to play an item from, as negotiated with the server.
#[derive(Clone, PartialEq, Eq)]
pub struct PlaybackSource {
    pub url: String,
    /// To send with every request for `url` when the player can send headers. The server does
    /// not ask for them on stream URLs today; a browser's `<video>` could not send them anyway.
    pub headers: Vec<(String, String)>,
    pub method: PlayMethod,
    /// `url` is an HLS playlist, not a file.
    pub hls: bool,
    /// Which version of the item this is. Needed for progress reports.
    pub media_source_id: String,
    /// Names this playback to the server. Needed for progress reports.
    pub play_session_id: Option<String>,
    /// Subtitles that are not in what `url` gives: the player fetches each by itself.
    pub subtitles: Vec<SubtitleFile>,
    /// The tracks inside the file that the server would have on for this user, from what the
    /// user set about languages and subtitles: where each stands among the file's tracks of
    /// its kind, counted from 1, which is how players number them. Only for a file played as
    /// it is ([`PlayMethod::DirectPlay`]) by a player that picks among its tracks; a
    /// conversion has the server's choice in it. No subtitle track means none of those in
    /// the file, though one of `subtitles` may be on.
    pub audio_track: Option<u32>,
    pub subtitle_track: Option<u32>,
    /// The server's number for each audio track the player will find, in the player's order
    /// of them: those inside a file played as it is, the first of them alone for a player
    /// that picks no tracks ([`PlayerCapabilities::picks_no_tracks`]), or the one a
    /// conversion has. For telling the server which one plays
    /// ([`NowPlaying::audio_stream`](crate::NowPlaying)).
    pub audio_streams: Vec<i32>,
    /// The same for subtitles: those inside a file played as it is, none of them for a
    /// player that picks no tracks, then `subtitles`, which the player gets one after the
    /// other.
    pub subtitle_streams: Vec<i32>,
    /// The language each of `audio_streams` says it is in, where it says one, and the same
    /// for `subtitle_streams`: for going back to a language somebody picked.
    pub audio_languages: Vec<Option<String>>,
    pub subtitle_languages: Vec<Option<String>>,
    /// Every audio stream the item has, whatever plays: a conversion has one of them in it,
    /// and another is had by asking again ([`Jellyfin::playback_source_with`]).
    pub audio_choices: Vec<StreamChoice>,
    /// The subtitles the server can deliver only drawn into the picture of a conversion:
    /// they are pictures themselves, as discs have them, and cannot be handed to the player
    /// beside it. Empty for a file played as it is by a player that picks among its tracks,
    /// and draws them itself; of one that picks none, asking for one of them is asking for
    /// a conversion.
    pub drawn_choices: Vec<StreamChoice>,
    /// The one of them that is drawn into this conversion.
    pub drawn: Option<i32>,
}

/// The streams the server is asked to deliver an item with, where it would pick others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// The media source they are streams of ([`PlaybackSource::media_source_id`]). The
    /// server takes a stream's number only together with this (seen on 12.4.0: alone, the
    /// number is passed over).
    pub source: String,
    /// The audio a conversion is to have in it: one of [`PlaybackSource::audio_choices`].
    pub audio: Option<i32>,
    /// The subtitles to have on from the start: the server's number for them, or -1 for
    /// none. One of [`PlaybackSource::drawn_choices`] is drawn into a conversion's picture.
    pub subtitles: Option<i32>,
}

/// One of the streams an item has, to ask for it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamChoice {
    /// The server's number for it.
    pub stream: i32,
    /// What the server calls it: its words for the language, the format and the channels.
    pub name: String,
    pub language: Option<String>,
}

/// Subtitles the server hands out as a file of their own, apart from the video.
#[derive(Clone, PartialEq, Eq)]
pub struct SubtitleFile {
    pub url: String,
    pub language: Option<String>,
    /// The title the subtitles came with, or else what sets them apart from others in
    /// their language: that they are forced, or for who does not hear. The language is
    /// said by itself, and the format by what plays them.
    pub title: Option<String>,
    /// The server would have these on from the start: its choice for this user, from what
    /// the user set about subtitles.
    pub on: bool,
    /// The server's number for them among the item's streams.
    pub stream: i32,
}

/// An address that is somebody else's may carry anything in its query.
impl fmt::Debug for SubtitleFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubtitleFile")
            .field("url", &self.url.split('?').next().unwrap_or_default())
            .field("language", &self.language)
            .field("title", &self.title)
            .field("on", &self.on)
            .finish()
    }
}

/// The URL of a converted stream carries the access token, and so do the headers.
impl fmt::Debug for PlaybackSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.url.split('?').next().unwrap_or_default();
        f.debug_struct("PlaybackSource")
            .field("url", &format_args!("{path}?<redacted>"))
            .field("method", &self.method)
            .field("hls", &self.hls)
            .field("media_source_id", &self.media_source_id)
            .field("play_session_id", &self.play_session_id)
            .finish_non_exhaustive()
    }
}

/// Where the stream the server numbers `index` stands among the streams of `kind` inside the
/// file, counted from 1. `None` when it is not one of them: no index, or a file of its own.
fn track_in_file(
    streams: &[types::MediaStream],
    kind: types::MediaStreamType,
    index: Option<i32>,
) -> Option<u32> {
    let index = index?;
    let place = streams
        .iter()
        .filter(|stream| stream.type_ == Some(kind) && stream.is_external != Some(true))
        .position(|stream| stream.index == Some(index))?;
    u32::try_from(place + 1).ok()
}

/// The subtitles among `streams` that the server hands out as files of their own. Which
/// those are follows from what the player said it takes (the profile's subtitle formats).
fn subtitle_files(
    base: &str,
    streams: Vec<types::MediaStream>,
    on: Option<i32>,
) -> Vec<SubtitleFile> {
    streams
        .into_iter()
        .filter(|stream| {
            stream.type_ == Some(types::MediaStreamType::Subtitle)
                && stream.delivery_method == Some(types::SubtitleDeliveryMethod::External)
        })
        .filter_map(|stream| {
            let number = stream.index?;
            let url = stream.delivery_url?;
            let url = if stream.is_external_url == Some(true) {
                url
            } else {
                // Relative to the server, which puts the token in the query. GET
                // /Videos/{..}/{..}/Subtitles/{..}/{..}/Stream.{format} lists no security
                // requirement in the spec and is answered without one, so the token is left out.
                format!("{base}{}", url.split('?').next().unwrap_or_default())
            };
            let marks = [
                (stream.is_forced, "Forced"),
                (stream.is_hearing_impaired, "SDH"),
            ];
            let marks: Vec<&str> = marks
                .into_iter()
                .filter_map(|(is, word)| (is == Some(true)).then_some(word))
                .collect();
            Some(SubtitleFile {
                url,
                language: stream.language,
                title: stream
                    .title
                    .or_else(|| (!marks.is_empty()).then(|| marks.join(" · "))),
                on: on == Some(number),
                stream: number,
            })
        })
        .collect()
}

impl Jellyfin {
    /// Asks the server how `item` should be played by a player with these capabilities.
    ///
    /// `max_bitrate` (bits per second) is the user's quality limit; anything above it gets
    /// converted down.
    pub async fn playback_source(
        &self,
        item: &ItemId,
        kind: MediaKind,
        capabilities: &PlayerCapabilities,
        max_bitrate: Option<u32>,
    ) -> Result<PlaybackSource> {
        self.playback_source_with(item, kind, capabilities, max_bitrate, None)
            .await
    }

    /// The same, with the streams the server is to deliver it with, from an earlier answer:
    /// the audio it puts into a conversion, the subtitles it has on or draws into one.
    /// `None` leaves the pick to the server. A file played as it is has all of them anyway,
    /// and starts with those; a player that picks no tracks gets a conversion, unless it
    /// is the file's first audio that is asked for. `limit` may be on how wide the picture
    /// is as well as on the bits.
    pub async fn playback_source_with(
        &self,
        item: &ItemId,
        kind: MediaKind,
        capabilities: &PlayerCapabilities,
        limit: impl Into<Limit>,
        wanted: Option<&Wanted>,
    ) -> Result<PlaybackSource> {
        let user_id = self.user_id()?;
        let item_id = parse_id(item)?;
        let profile = device_profile(capabilities, limit.into());
        let body = types::PlaybackInfoDto {
            user_id: Some(user_id),
            max_streaming_bitrate: profile.max_streaming_bitrate,
            device_profile: Some(profile),
            media_source_id: wanted.map(|wanted| wanted.source.clone()),
            audio_stream_index: wanted.and_then(|wanted| wanted.audio),
            subtitle_stream_index: wanted.and_then(|wanted| wanted.subtitles),
            ..Default::default()
        };
        let answer = self
            .api
            .get_posted_playback_info()
            .item_id(item_id)
            .body(body)
            .send()
            .await?
            .into_inner();

        if let Some(refusal) = answer.error_code {
            return Err(match refusal {
                types::PlaybackErrorCode::NotAllowed => Error::Forbidden,
                types::PlaybackErrorCode::RateLimitExceeded => Error::Status(429),
                _ => Error::NoCompatibleStream,
            });
        }
        // ponytail: first version only; let the user pick when items with several versions matter.
        let source = answer
            .media_sources
            .into_iter()
            .next()
            .ok_or(Error::NoCompatibleStream)?;
        let media_source_id = source
            .id
            .ok_or_else(|| Error::invalid("media source without an id"))?;
        let streams = source.media_streams.unwrap_or_default();
        let direct = source.supports_direct_play == Some(true);
        // Whether the player has a say about the tracks inside a file played as it is.
        let picks = direct && !capabilities.picks_no_tracks;
        let inside = |kind| -> Vec<i32> {
            let of_kind = |stream: &&types::MediaStream| {
                stream.type_ == Some(kind) && stream.is_external != Some(true)
            };
            let numbers = streams.iter().filter(of_kind);
            numbers.filter_map(|stream| stream.index).collect()
        };
        let (audio_streams, mut subtitle_streams) = if picks {
            (
                inside(types::MediaStreamType::Audio),
                inside(types::MediaStreamType::Subtitle),
            )
        } else if direct {
            // All that such a player plays of what is inside a file: its first audio.
            let mut audio = inside(types::MediaStreamType::Audio);
            audio.truncate(1);
            (audio, Vec::new())
        } else {
            // What a conversion has in it: the one audio stream that was picked.
            (
                source.default_audio_stream_index.into_iter().collect(),
                Vec::new(),
            )
        };
        let (audio_track, subtitle_track) = if picks {
            let track = |kind, index| track_in_file(&streams, kind, index);
            (
                track(
                    types::MediaStreamType::Audio,
                    source.default_audio_stream_index,
                ),
                track(
                    types::MediaStreamType::Subtitle,
                    source.default_subtitle_stream_index,
                ),
            )
        } else {
            (None, None)
        };
        let choice = |stream: &types::MediaStream, kind: &str| {
            let number = stream.index?;
            let called = [&stream.display_title, &stream.title, &stream.language];
            let name = called.into_iter().flatten().next().cloned();
            Some(StreamChoice {
                stream: number,
                name: name.unwrap_or_else(|| format!("{kind} {number}")),
                language: stream.language.clone(),
            })
        };
        let audio_choices = streams
            .iter()
            .filter(|stream| stream.type_ == Some(types::MediaStreamType::Audio))
            .filter_map(|stream| choice(stream, "Audio"))
            .collect();
        // What the server says it would "encode": only a conversion has a picture to draw
        // them into. A player that picks among the tracks of a file draws them all itself.
        let drawn_choices: Vec<StreamChoice> = streams
            .iter()
            .filter(|stream| {
                !picks
                    && stream.type_ == Some(types::MediaStreamType::Subtitle)
                    && stream.delivery_method == Some(types::SubtitleDeliveryMethod::Encode)
            })
            .filter_map(|stream| choice(stream, "Subtitles"))
            .collect();
        let drawn = source
            .default_subtitle_stream_index
            .filter(|on| drawn_choices.iter().any(|choice| choice.stream == *on));
        let said: Vec<(i32, Option<String>)> = streams
            .iter()
            .filter_map(|stream| Some((stream.index?, stream.language.clone())))
            .collect();
        let subtitles = subtitle_files(
            self.base_url(),
            streams,
            source.default_subtitle_stream_index,
        );
        subtitle_streams.extend(subtitles.iter().map(|file| file.stream));
        let languages = |numbers: &[i32]| -> Vec<Option<String>> {
            let language = |number: &i32| {
                let stream = said.iter().find(|(index, _)| index == number);
                stream.and_then(|(_, language)| language.clone())
            };
            numbers.iter().map(language).collect()
        };
        let audio_languages = languages(&audio_streams);
        let subtitle_languages = languages(&subtitle_streams);

        // `SupportsDirectStream` says nothing more: the server computes it from the same
        // expression (Jellyfin.Api/Helpers/MediaInfoHelper.cs at v12.4, where direct stream is
        // switched off), and gives a `TranscodingUrl` whenever direct play is not possible.
        let (url, method, hls) = if source.supports_direct_play == Some(true) {
            let prefix = match kind {
                MediaKind::Video => "Videos",
                MediaKind::Audio => "Audio",
            };
            // GET /Videos/{itemId}/stream and /Audio/{itemId}/stream in the spec: `static` serves
            // the file untouched. Neither lists a security requirement, so no token goes in.
            let mut url = Url::parse(&format!("{}/{prefix}/{item_id}/stream", self.base_url()))
                .map_err(|error| Error::invalid(format!("stream address: {error}")))?;
            {
                let mut query = url.query_pairs_mut();
                query.append_pair("static", "true");
                query.append_pair("mediaSourceId", &media_source_id);
                query.append_pair("deviceId", &self.identity.device_id);
                if let Some(session) = &answer.play_session_id {
                    query.append_pair("playSessionId", session);
                }
                if let Some(tag) = &source.e_tag {
                    query.append_pair("tag", tag);
                }
            }
            (url.into(), PlayMethod::DirectPlay, false)
        } else {
            // Relative to the server, and already carrying the token: the server put it there.
            let path = source.transcoding_url.ok_or(Error::NoCompatibleStream)?;
            let hls = source.transcoding_sub_protocol == Some(types::MediaStreamProtocol::Hls);
            (
                format!("{}{path}", self.base_url()),
                PlayMethod::Transcode,
                hls,
            )
        };

        Ok(PlaybackSource {
            url,
            headers: vec![("Authorization".to_owned(), self.authorization())],
            method,
            hls,
            media_source_id,
            play_session_id: answer.play_session_id,
            subtitles,
            audio_track,
            subtitle_track,
            audio_streams,
            subtitle_streams,
            audio_languages,
            subtitle_languages,
            audio_choices,
            drawn_choices,
            drawn,
        })
    }
}
