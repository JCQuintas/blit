//! The backend-neutral player interface (PLAN.md §4.3). libmpv, the browser's `<video>` element
//! and the test fake all sit behind it.

use domain::{MediaKind, PlayerCapabilities};
use std::{fmt, time::Duration};
use url::Url;
use web_time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerError(pub String);

impl fmt::Display for PlayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PlayerError {}

pub type Result<T> = std::result::Result<T, PlayerError>;

/// Everything a player needs to start one item.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadRequest {
    pub url: Url,
    /// Audio-only items need no video output at all.
    pub kind: MediaKind,
    pub start: Duration,
    /// Extra HTTP headers, e.g. authorization. Keeps tokens out of URLs.
    pub headers: Vec<(String, String)>,
    pub audio_track: Option<TrackId>,
    pub subtitle_track: SubtitleStart,
    /// Subtitles that are files of their own. The playback session takes them out and adds
    /// them once the file is open ([`Player::add_external_subtitle`]); a player never sees
    /// them here.
    pub external_subtitles: Vec<(Url, SubMeta)>,
}

/// The subtitles a file starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleStart {
    /// Whatever the player makes of the file and of what the file marks.
    #[default]
    PlayersChoice,
    /// None, whatever the file marks.
    Off,
    Track(TrackId),
}

impl LoadRequest {
    pub fn new(url: Url, kind: MediaKind) -> Self {
        Self {
            url,
            kind,
            start: Duration::ZERO,
            headers: Vec::new(),
            audio_track: None,
            subtitle_track: SubtitleStart::PlayersChoice,
            external_subtitles: Vec::new(),
        }
    }
}

/// An absolute, frame-precise position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekTarget(pub Duration);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrackKind {
    Video,
    Audio,
    Subtitle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrackId(pub i64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub id: TrackId,
    pub kind: TrackKind,
    pub title: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub notes: TrackNotes,
    pub selected: bool,
}

/// What else a player knows of a track, to tell it from another in the same language.
/// None of it where a player does not know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackNotes {
    /// Subtitles for only what is said in another language than the rest.
    pub forced: bool,
    /// Subtitles for who does not hear: what sounds is written out too.
    pub hearing_impaired: bool,
    /// From a file of its own, not from inside what plays.
    pub external: bool,
    /// How many channels of sound it has.
    pub channels: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubMeta {
    pub title: Option<String>,
    pub language: Option<String>,
    /// Switched to as soon as it is added.
    pub selected: bool,
}

/// What the window gives a player so it can show video: one variant per platform kind, as
/// settled by the Step 0 spike (docs/decisions 0002, 0003, 0006). Pointers travel as integers;
/// the player that accepts a variant documents what they must point to and for how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VideoSurface {
    /// macOS: the picture goes to an `NSView` that the player made beforehand and the UI embeds.
    /// Nothing is passed in.
    AppKit,
    /// Wayland: the window's `wl_display` and `wl_surface`. The player adds a subsurface below.
    Wayland { display: usize, surface: usize },
    /// X11: the window id. The player embeds a child window.
    Xcb { window: u32 },
    /// Windows: the window's handle (`HWND`). The player embeds a child window.
    Win32 { window: isize },
    /// Web: the player owns a `<video>` element under the canvas. Nothing is passed in.
    Dom,
}

/// Frames that did not make it to the display in time, since the item was loaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LateFrames {
    /// Left out, by the decoder to catch up or by the output for coming after their time.
    pub dropped: u64,
    /// Shown, but later than they were due.
    pub delayed: u64,
}

/// Where playback is, and when that was sampled. The timestamp is what makes clock
/// synchronisation possible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerSnapshot {
    pub position: Duration,
    pub at: Instant,
    pub paused: bool,
    pub rate: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The item played to its end.
    Eof,
    /// Playback was stopped or replaced by another item.
    Stopped,
    /// Playback failed; an [`PlayerEvent::Error`] says why.
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoParams {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    Loaded {
        duration: Option<Duration>,
        tracks: Vec<Track>,
    },
    PositionChanged {
        pos: Duration,
        at: Instant,
    },
    Paused(bool),
    /// Playback is stalled waiting for data. Must be reliable: SyncPlay reports it to the group.
    Buffering(bool),
    Seeked,
    EndOfFile {
        reason: EndReason,
    },
    TracksChanged(Vec<Track>),
    Error(PlayerError),
    VideoParams(VideoParams),
    /// The sound now leaves undecoded, for a receiver to decode, or no longer does. Asking for
    /// it ([`Player::set_passthrough`]) is not enough: what plays has to have such sound, and
    /// the audio device has to take it.
    AudioPassedThrough(bool),
}

/// A media player. Implementations deliver their [`PlayerEvent`]s out of band (a channel given at
/// construction); whoever drives the session forwards them to
/// [`PlaybackSession::handle_player_event`](crate::PlaybackSession::handle_player_event).
///
/// Nothing here assumes video: a player must work with no surface attached.
pub trait Player: Send {
    /// Starts an item, replacing the current one and any appended one.
    fn load(&mut self, request: LoadRequest) -> Result<()>;
    /// Queues the item to play gaplessly after the current one. A player holds at most one such
    /// item: appending again replaces it.
    fn append(&mut self, request: LoadRequest) -> Result<()>;
    /// Takes back the item given with [`Player::append`], if there is one. The current item
    /// plays on and then simply ends.
    fn clear_appended(&mut self);
    fn set_paused(&mut self, paused: bool);
    fn seek(&mut self, target: SeekTarget);
    /// Playback speed. Required for SyncPlay drift correction.
    fn set_rate(&mut self, rate: f64);
    fn set_volume(&mut self, volume: f32);
    fn set_muted(&mut self, muted: bool);
    /// Whether [`Player::set_passthrough`] does anything here. Where it does not, nobody is
    /// offered it.
    fn can_pass_through(&self) -> bool {
        false
    }
    /// Hands surround sound that comes compressed (Dolby Digital, DTS and their kin) to the
    /// audio device as it is, for a receiver to decode, where the device takes it; everything
    /// else is decoded here as before. [`PlayerEvent::AudioPassedThrough`] says when that
    /// happens. Volume and mute are the receiver's then.
    fn set_passthrough(&mut self, _on: bool) {}
    fn select_track(&mut self, kind: TrackKind, id: Option<TrackId>);
    fn add_external_subtitle(&mut self, url: Url, meta: SubMeta);
    /// How much of the bottom of the picture is covered by something drawn over it, such as
    /// controls, as a fraction of its height. Subtitles are kept above it. A player that draws
    /// no subtitles has nothing to do.
    fn set_covered_bottom(&mut self, _fraction: f32) {}
    /// How many times as big as it draws them by itself the player is to draw subtitles
    /// that are text. Those that are pictures stay as they were made.
    fn set_subtitle_scale(&mut self, _times: f32) {}
    /// How the player is to draw subtitles that are text and say nothing of their look
    /// themselves. Pictures, and text a file styles itself, stay as they were made.
    fn set_subtitle_look(&mut self, _look: SubtitleLook) {}
    fn attach_surface(&mut self, surface: VideoSurface) -> Result<()>;
    fn detach_surface(&mut self);
    fn stop(&mut self);
    fn snapshot(&self) -> PlayerSnapshot;
    /// What the player counts of frames that came late, where it counts them. For measuring
    /// (plan §6.7), never to decide anything by.
    fn late_frames(&self) -> Option<LateFrames> {
        None
    }
    /// What this player can take. Whoever negotiates playback with a server asks here, so
    /// nothing outside a player assumes what it can play.
    fn capabilities(&self) -> PlayerCapabilities;
}

/// How subtitles that are text are drawn, where they do not say so themselves
/// (docs/decisions/0069).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SubtitleLook {
    pub colour: SubtitleColour,
    pub edge: SubtitleEdge,
    pub back: SubtitleBack,
    pub weight: SubtitleWeight,
    pub opacity: SubtitleOpacity,
    pub position: SubtitlePosition,
    pub edge_colour: SubtitleEdgeColour,
}

/// What colour the line around the letters is, or their shadow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleEdgeColour {
    #[default]
    Black,
    Grey,
    White,
    Red,
    Blue,
}

impl SubtitleEdgeColour {
    /// Red, green and blue.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Black => [0, 0, 0],
            Self::Grey => [0x60, 0x60, 0x60],
            Self::White => [0xff, 0xff, 0xff],
            Self::Red => [0xc8, 0x1e, 0x1e],
            Self::Blue => [0x1e, 0x46, 0xc8],
        }
    }
}

/// How heavy the letters are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleWeight {
    #[default]
    Regular,
    Bold,
}

/// How much of the letters there is: less lets the picture through them, for a dark room
/// they are too bright in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleOpacity {
    #[default]
    Full,
    ThreeQuarters,
    Half,
}

impl SubtitleOpacity {
    /// Of 255.
    pub fn alpha(self) -> u8 {
        match self {
            Self::Full => 0xff,
            Self::ThreeQuarters => 0xbf,
            Self::Half => 0x80,
        }
    }
}

/// How high the lines stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitlePosition {
    /// Where they are by themselves, at the bottom.
    #[default]
    Bottom,
    Raised,
    High,
}

impl SubtitlePosition {
    /// How much of the bottom of the picture is kept free under the lines, as a fraction
    /// of its height: as what covers the bottom keeps it free
    /// ([`Player::set_covered_bottom`]), and the more of the two holds.
    pub fn raised(self) -> f32 {
        match self {
            Self::Bottom => 0.,
            Self::Raised => 0.1,
            Self::High => 0.2,
        }
    }
}

/// What colour the letters are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleColour {
    #[default]
    White,
    Yellow,
    Cyan,
    Green,
}

impl SubtitleColour {
    /// Red, green and blue.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::White => [0xff, 0xff, 0xff],
            Self::Yellow => [0xff, 0xe6, 0x4d],
            Self::Cyan => [0x6b, 0xe4, 0xff],
            Self::Green => [0x86, 0xf9, 0x7a],
        }
    }
}

/// What tells the letters from the picture around them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleEdge {
    /// A line around each letter.
    #[default]
    Outline,
    /// A shadow under each.
    Shadow,
    None,
}

/// What is behind the letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleBack {
    /// The picture.
    #[default]
    None,
    /// A box that lets half of the picture through.
    Dim,
    /// A black box.
    Black,
}
