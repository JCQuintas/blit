//! Playback negotiation: the server is told what the player can take and answers how to play.

use crate::{Error, Jellyfin, Result, items::parse_id, profile::device_profile};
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
        let user_id = self.user_id()?;
        let item_id = parse_id(item)?;
        let profile = device_profile(capabilities, max_bitrate);
        let body = types::PlaybackInfoDto {
            user_id: Some(user_id),
            max_streaming_bitrate: profile.max_streaming_bitrate,
            device_profile: Some(profile),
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
        })
    }
}
