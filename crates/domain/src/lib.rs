//! App-level models shared by every crate. No I/O, no UI, nothing Jellyfin-specific.

mod capabilities;
mod media;

pub use capabilities::{
    AudioCapabilities, AudioCodec, AudioFormat, Container, PlayerCapabilities, SubtitleDelivery,
    SubtitleFormat, VideoCapabilities, VideoCodec, VideoFormat,
};
pub use media::{
    Details, ImageKind, ItemImage, ItemKind, Library, LibraryKind, MediaItem, Page, Person,
    PersonKind, PictureFacts, Segment, SegmentKind, Thumbnails, UserData,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use uuid::Uuid;

/// Identifies a media item on the server. Only the `jellyfin` crate looks inside; everything else
/// hands it back unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemId(pub String);

impl From<&str> for ItemId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaKind {
    Video,
    Audio,
}

/// Identifies one entry of a play queue. Distinct from [`ItemId`]: the same item can be queued
/// twice, and SyncPlay play queues bring their own entry ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QueueId(Uuid);

impl QueueId {
    /// A new id, unique within this process. Counter-based, so it needs no random source
    /// (which matters on wasm).
    pub fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(Uuid::from_u128(u128::from(
            NEXT.fetch_add(1, Ordering::Relaxed),
        )))
    }

    /// Wraps an id assigned elsewhere, e.g. by the server.
    pub fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

/// One entry of a play queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueItem {
    pub queue_id: QueueId,
    pub item_id: ItemId,
    pub kind: MediaKind,
    pub title: String,
}

impl QueueItem {
    pub fn new(item_id: impl Into<ItemId>, kind: MediaKind, title: impl Into<String>) -> Self {
        Self {
            queue_id: QueueId::fresh(),
            item_id: item_id.into(),
            kind,
            title: title.into(),
        }
    }
}
