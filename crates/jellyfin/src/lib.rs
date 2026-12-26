//! Jellyfin client for the app: the small, typed surface the rest of the workspace uses.
//!
//! Requests and wire models come from the generated `jellyfin-api` crate; this crate decides what
//! is asked, maps answers into `domain` types, and keeps the generated types from leaking out.
//! Everything is `async` over `reqwest`, which is `fetch` in the browser: nothing here depends on
//! a particular runtime.

mod client;
mod clock;
mod discovery;
mod error;
mod group;
mod identity;
mod images;
mod items;
mod playback;
mod profile;
mod remote;
mod reporting;
mod socket;
mod thumbnails;

pub use client::{CodeSignIn, Jellyfin, ServerInfo, Session};
pub use clock::{ClockSample, ServerClock, ServerTime};
pub use discovery::{DISCOVERY_PORT, DISCOVERY_QUESTION, NearbyServer};
pub use error::{Error, Result};
pub use group::{
    Group, GroupCommand, GroupId, GroupMessage, GroupOrder, GroupQueue, GroupRepeat, GroupReport,
    GroupState, Refusal,
};
pub use identity::ClientIdentity;
pub use items::{Filters, ItemQuery, Only, SortBy};
pub use playback::{PlayMethod, PlaybackSource, StreamChoice, SubtitleFile, Wanted};
pub use profile::Limit;
pub use remote::{PlayOrder, RemoteCommand, RemoteKey};
pub use reporting::NowPlaying;
pub use socket::{Incoming, Received, SocketHandlers, SocketProtocol, SocketRequest};
