//! What the app knows about libraries and the things in them.

use crate::ItemId;
use std::time::Duration;

/// What a library holds. Views are registered per kind; anything else falls back to a generic grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryKind {
    Movies,
    Shows,
    Music,
    Playlists,
    Collections,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    pub id: ItemId,
    pub name: String,
    pub kind: LibraryKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Movie,
    Series,
    Season,
    Episode,
    Audio,
    MusicAlbum,
    MusicArtist,
    Playlist,
    Collection,
    Folder,
    Other,
}

/// A user's relationship with an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserData {
    pub played: bool,
    pub favorite: bool,
    /// Where to resume from; zero when there is nothing to resume.
    pub resume_position: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaItem {
    pub id: ItemId,
    pub name: String,
    pub kind: ItemKind,
    pub production_year: Option<i32>,
    pub runtime: Option<Duration>,
    pub overview: Option<String>,
    /// For episodes and seasons.
    pub series_name: Option<String>,
    /// Episode number within its season, or season number for a season.
    pub index_number: Option<i32>,
    /// For episodes: the season number.
    pub parent_index_number: Option<i32>,
    pub user_data: UserData,
    /// Cache key of the primary image, if the item has one.
    pub primary_image_tag: Option<String>,
}

/// One page of a larger result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Index of the first item within the whole result.
    pub start: usize,
    /// Size of the whole result.
    pub total: usize,
}
