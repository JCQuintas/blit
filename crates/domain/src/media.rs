//! What the app knows about libraries and the things in them.

use crate::{ItemId, MediaKind};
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

/// Which of an item's pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageKind {
    /// The poster or cover.
    Primary,
    /// The wide picture shown behind an item's details.
    Backdrop,
}

/// A picture to show for an item, as the server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemImage {
    /// The item the picture belongs to and is asked for by. Usually the item itself; a season
    /// without a picture of its own shows its series'.
    pub item: ItemId,
    /// Changes whenever the picture does, so a picture can be cached under it for good.
    pub tag: String,
    /// A short text that decodes to a blur of the picture, to show until it has loaded.
    pub blurhash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaItem {
    pub id: ItemId,
    pub name: String,
    pub kind: ItemKind,
    /// Something with things in it, to be opened and looked into: a library, a series, a
    /// season, a folder.
    pub is_folder: bool,
    /// What it plays as, if it can be played by itself.
    pub playable: Option<MediaKind>,
    pub production_year: Option<i32>,
    pub runtime: Option<Duration>,
    pub overview: Option<String>,
    /// For episodes and seasons.
    pub series_name: Option<String>,
    /// Episode number within its season, or season number for a season.
    pub index_number: Option<i32>,
    /// For episodes: the season number.
    pub parent_index_number: Option<i32>,
    /// For episodes and seasons: the series they are of.
    pub series: Option<ItemId>,
    pub user_data: UserData,
    pub primary_image: Option<ItemImage>,
    /// The first backdrop, if the item has any.
    pub backdrop_image: Option<ItemImage>,
}

/// What someone did for an item, as far as a page about it tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonKind {
    Actor,
    Director,
    Writer,
    Other,
}

/// Someone who had a part in an item.
// ponytail: a name and a part. Their picture and a page of what else they are in want the
// person's id and picture tag from the server, which are there to be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub kind: PersonKind,
    /// The part played, for an actor.
    pub role: Option<String>,
}

/// One item with what a listing leaves out.
#[derive(Clone, Debug, PartialEq)]
pub struct Details {
    pub item: MediaItem,
    pub tagline: Option<String>,
    pub genres: Vec<String>,
    /// Out of ten.
    pub community_rating: Option<f32>,
    /// For what ages, as the item's country words it: "PG", "12".
    pub official_rating: Option<String>,
    pub people: Vec<Person>,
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
