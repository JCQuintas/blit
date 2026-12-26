//! Playback core: the [`Player`] abstraction, the play [`Queue`], and the [`PlaybackSession`] that
//! routes every playback command through a pluggable [`PlaybackAuthority`].
//!
//! Nothing here does I/O, spawns tasks or reads a clock. Callers pass the current [`Instant`] in
//! and feed player events in; the session answers with [`SessionEvent`]s and a next deadline.
//! That keeps the crate identical on native and wasm and makes it testable without a runtime
//! (docs/decisions/0008-player-core.md).

mod authority;
pub mod fake;
mod group;
mod player;
mod queue;
pub mod reporting;
mod session;

pub use authority::{
    AuthorityCtx, CommandSource, Disposition, LocalAuthority, PlaybackAuthority, PlaybackCommand,
};
pub use group::{GroupAct, GroupAsk, GroupAuthority, GroupPlace};
pub use player::{
    EndReason, LateFrames, LoadRequest, Player, PlayerError, PlayerEvent, PlayerSnapshot, Result,
    SeekTarget, SubMeta, SubtitleBack, SubtitleColour, SubtitleEdge, SubtitleEdgeColour,
    SubtitleLook, SubtitleOpacity, SubtitlePosition, SubtitleStart, SubtitleWeight, Track, TrackId,
    TrackKind, TrackNotes, VideoParams, VideoSurface,
};
pub use queue::{Advance, Queue, RepeatMode};
pub use session::{PlaybackSession, PlaybackState, SessionEvent, SourcePurpose, Status};
/// Monotonic time that also works in the browser.
pub use web_time::Instant;
