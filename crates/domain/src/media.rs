//! What the app knows about libraries and the things in them.

use crate::{ItemId, MediaKind};
use serde::{Deserialize, Serialize};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// Somebody who had a part in other items; what they are in is asked for by them.
    Person,
    Other,
}

/// A user's relationship with an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserData {
    pub played: bool,
    pub favorite: bool,
    /// Where to resume from; zero when there is nothing to resume.
    pub resume_position: Duration,
}

/// Which of an item's pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageKind {
    /// The poster or cover.
    Primary,
    /// The wide picture shown behind an item's details.
    Backdrop,
}

/// A picture to show for an item, as the server describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemImage {
    /// The item the picture belongs to and is asked for by. Usually the item itself; a season
    /// without a picture of its own shows its series'.
    pub item: ItemId,
    /// Changes whenever the picture does, so a picture can be cached under it for good.
    pub tag: String,
    /// A short text that decodes to a blur of the picture, to show until it has loaded.
    pub blurhash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersonKind {
    Actor,
    Director,
    Writer,
    Other,
}

/// Someone who had a part in an item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Who it is to the server: what else they are in is asked for by it.
    pub id: Option<ItemId>,
    pub name: String,
    pub kind: PersonKind,
    /// The part played, for an actor.
    pub role: Option<String>,
    /// A picture of them, where the server has one.
    pub image: Option<ItemImage>,
}

/// One item with what a listing leaves out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Details {
    pub item: MediaItem,
    pub tagline: Option<String>,
    pub genres: Vec<String>,
    /// Out of ten.
    pub community_rating: Option<f32>,
    /// For what ages, as the item's country words it: "PG", "12".
    pub official_rating: Option<String>,
    pub people: Vec<Person>,
    /// The companies that made it.
    pub studios: Vec<String>,
    /// Its picture, where it is a video the server has looked into.
    pub picture: Option<PictureFacts>,
    /// The languages its sound is in, as its file says them (mostly three letters), each
    /// once and in the file's order; and those of its subtitles.
    pub audio_languages: Vec<String>,
    pub subtitle_languages: Vec<String>,
}

/// How big a video's picture is, and what its range of light is called where that is
/// wider than the ordinary ("HDR10", "Dolby Vision").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureFacts {
    pub width: u32,
    pub height: u32,
    pub range: Option<String>,
}

/// One page of a larger result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Index of the first item within the whole result.
    pub start: usize,
    /// Size of the whole result.
    pub total: usize,
}

/// A stretch of a video that many would rather not sit through, as a server knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub kind: SegmentKind,
    pub start: Duration,
    pub end: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    Intro,
    /// The credits at the end.
    Outro,
    Recap,
    Preview,
    Commercial,
}

/// Small pictures of moments of a video, kept on sheets of several: the first is of the
/// start, and each next one of `every` later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thumbnails {
    pub every: Duration,
    pub count: u32,
    /// The size of one of them, in pixels.
    pub width: u32,
    pub height: u32,
    /// How many a sheet has across and down. A sheet is filled row by row.
    pub columns: u32,
    pub rows: u32,
}

impl Thumbnails {
    /// Where the picture of `time` is: on which sheet, counted from 0, and in which column
    /// and row of it. Past the last picture it is the last one; `None` if there are none.
    pub fn at(&self, time: Duration) -> Option<(u32, u32, u32)> {
        let last = self.count.checked_sub(1)?;
        let on_a_sheet = self.columns.checked_mul(self.rows).filter(|n| *n > 0)?;
        let number = time.as_millis().checked_div(self.every.as_millis())?;
        let number = u32::try_from(number).unwrap_or(last).min(last);
        let on_its_sheet = number % on_a_sheet;
        Some((
            number / on_a_sheet,
            on_its_sheet % self.columns,
            on_its_sheet / self.columns,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_found_on_its_sheet_by_column_and_row() {
        let mut shown = Thumbnails {
            every: Duration::from_secs(10),
            count: 36,
            width: 320,
            height: 178,
            columns: 10,
            rows: 10,
        };
        let at = |shown: &Thumbnails, seconds| shown.at(Duration::from_secs(seconds));
        assert_eq!(at(&shown, 0), Some((0, 0, 0)));
        assert_eq!(at(&shown, 9), Some((0, 0, 0)));
        assert_eq!(at(&shown, 95), Some((0, 9, 0)));
        assert_eq!(at(&shown, 100), Some((0, 0, 1)));
        assert_eq!(at(&shown, 359), Some((0, 5, 3)));
        // Past the last one: the last one.
        assert_eq!(at(&shown, 3600), Some((0, 5, 3)));
        assert_eq!(shown.at(Duration::MAX), Some((0, 5, 3)));
        // More than a sheet holds.
        shown.count = 250;
        assert_eq!(at(&shown, 1005), Some((1, 0, 0)));
        assert_eq!(at(&shown, 2495), Some((2, 9, 4)));
        // Nothing to find anything on.
        for nothing in [
            Thumbnails { count: 0, ..shown },
            Thumbnails {
                columns: 0,
                ..shown
            },
            Thumbnails {
                every: Duration::ZERO,
                ..shown
            },
        ] {
            assert_eq!(at(&nothing, 5), None);
        }
    }
}
