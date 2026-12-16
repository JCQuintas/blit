//! What a player can play, in terms that belong to no server.
//!
//! Each player reports this (mpv plays nearly everything, a browser has to be asked format by
//! format), and the server client turns it into whatever its server wants to be told.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Container {
    Mp4,
    Mkv,
    Webm,
    Mov,
    /// MPEG transport stream.
    Ts,
    Mp3,
    Flac,
    Ogg,
    Wav,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoCodec {
    H264,
    Hevc,
    Av1,
    Vp9,
    Vp8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioCodec {
    Aac,
    Mp3,
    Opus,
    Flac,
    Vorbis,
    Ac3,
    Eac3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SubtitleFormat {
    Srt,
    Vtt,
    Ass,
    Ssa,
    /// Blu-ray bitmap subtitles.
    Pgs,
    /// DVD bitmap subtitles.
    VobSub,
}

/// How a subtitle track reaches the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SubtitleDelivery {
    /// Read from the media file by the player.
    Embedded,
    /// Fetched as a file of its own.
    External,
}

/// A family of video files. An empty list means "any".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub containers: Vec<Container>,
    pub video_codecs: Vec<VideoCodec>,
    pub audio_codecs: Vec<AudioCodec>,
}

/// A family of audio files. An empty list means "any".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub containers: Vec<Container>,
    pub codecs: Vec<AudioCodec>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VideoCapabilities {
    /// Played as they are.
    pub direct: Vec<VideoFormat>,
    /// What to convert to when a file is not playable as it is, delivered as HLS: the segment
    /// container (`Ts` or `Mp4`) and the codecs in order of preference. Here nothing may be left
    /// empty; `None` means the player cannot take converted video at all. List every codec the
    /// player can take this way, not just a favourite: a stream that already has one of them
    /// can then be passed through instead of re-encoded.
    pub converted: Option<VideoFormat>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioCapabilities {
    /// Played as they are.
    pub direct: Vec<AudioFormat>,
    /// What to convert to when a file is not playable as it is. Nothing may be left empty.
    pub converted: Option<AudioFormat>,
}

/// Everything a player can take. The default can play nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerCapabilities {
    pub video: VideoCapabilities,
    pub audio: AudioCapabilities,
    /// Subtitles the player shows itself. Anything else has to be drawn into the picture by the
    /// server.
    pub subtitles: Vec<(SubtitleFormat, SubtitleDelivery)>,
    /// The player takes a file whole, without a say about the tracks inside it: it plays
    /// the first audio track there and shows none of the subtitles. So a browser's player.
    /// Other audio then has to come in a conversion, and subtitles as files beside the
    /// video or in a conversion's picture.
    pub picks_no_tracks: bool,
}
