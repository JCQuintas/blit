//! Telling the server what is playing. It shows that to other clients, remembers where the user
//! stopped, and ends a conversion that nobody watches any more.
//!
//! The three calls are `POST /Sessions/Playing`, `/Sessions/Playing/Progress` and
//! `/Sessions/Playing/Stopped` in the spec. When to make them is decided elsewhere
//! (`player::reporting`); this is only how.

use crate::{Jellyfin, PlayMethod, Result, items::parse_id};
use domain::ItemId;
use jellyfin_api::types;
use std::time::Duration;
use uuid::Uuid;

/// One playback at one moment, as the server is told about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NowPlaying {
    pub item: ItemId,
    /// From the negotiation: [`PlaybackSource::media_source_id`](crate::PlaybackSource).
    pub media_source_id: String,
    /// From the negotiation too. It ties the reports to the stream the server is producing.
    pub play_session_id: Option<String>,
    pub method: PlayMethod,
    pub position: Duration,
    pub paused: bool,
    /// The server's number for the audio stream that plays, if known
    /// ([`PlaybackSource::audio_streams`](crate::PlaybackSource)).
    pub audio_stream: Option<i32>,
    /// And for the subtitles that show; -1 for none. A server that remembers what a user
    /// chose takes it from the reports of progress.
    pub subtitle_stream: Option<i32>,
}

/// Jellyfin counts time in ticks of 100 nanoseconds.
pub(crate) fn ticks(time: Duration) -> i64 {
    i64::try_from(time.as_nanos() / 100).unwrap_or(i64::MAX)
}

fn method(method: PlayMethod) -> types::PlayMethod {
    match method {
        PlayMethod::DirectPlay => types::PlayMethod::DirectPlay,
        PlayMethod::Transcode => types::PlayMethod::Transcode,
    }
}

impl Jellyfin {
    /// Checked before anything is sent: reports need a signed-in user and a well-formed item id.
    fn reportable(&self, playing: &NowPlaying) -> Result<Uuid> {
        self.user_id()?;
        parse_id(&playing.item)
    }

    pub async fn report_started(&self, playing: &NowPlaying) -> Result<()> {
        let body = types::PlaybackStartInfo {
            item_id: Some(self.reportable(playing)?),
            media_source_id: Some(playing.media_source_id.clone()),
            play_session_id: playing.play_session_id.clone(),
            play_method: Some(method(playing.method)),
            position_ticks: Some(ticks(playing.position)),
            is_paused: Some(playing.paused),
            audio_stream_index: playing.audio_stream,
            subtitle_stream_index: playing.subtitle_stream,
            can_seek: Some(true),
            ..Default::default()
        };
        self.api.report_playback_start().body(body).send().await?;
        Ok(())
    }

    pub async fn report_progress(&self, playing: &NowPlaying) -> Result<()> {
        let body = types::PlaybackProgressInfo {
            item_id: Some(self.reportable(playing)?),
            media_source_id: Some(playing.media_source_id.clone()),
            play_session_id: playing.play_session_id.clone(),
            play_method: Some(method(playing.method)),
            position_ticks: Some(ticks(playing.position)),
            is_paused: Some(playing.paused),
            audio_stream_index: playing.audio_stream,
            subtitle_stream_index: playing.subtitle_stream,
            can_seek: Some(true),
            ..Default::default()
        };
        self.api
            .report_playback_progress()
            .body(body)
            .send()
            .await?;
        Ok(())
    }

    /// `playing.position` is where playback ended; the server keeps it as the place to resume.
    pub async fn report_stopped(&self, playing: &NowPlaying) -> Result<()> {
        let body = types::PlaybackStopInfo {
            item_id: Some(self.reportable(playing)?),
            media_source_id: Some(playing.media_source_id.clone()),
            play_session_id: playing.play_session_id.clone(),
            position_ticks: Some(ticks(playing.position)),
            ..Default::default()
        };
        self.api.report_playback_stopped().body(body).send().await?;
        Ok(())
    }
}
