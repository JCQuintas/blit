//! Browsing: item queries and the mapping from wire models to `domain` models.

use crate::{Error, Jellyfin, Result};
use domain::{
    Details, ItemId, ItemImage, ItemKind, Library, LibraryKind, MediaItem, MediaKind, Page, Person,
    PersonKind, PictureFacts, Segment, SegmentKind, UserData,
};
use jellyfin_api::types;
use std::{collections::HashMap, time::Duration};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    Name,
    DateAdded,
    PremiereDate,
    CommunityRating,
    Random,
}

/// Which of what a query matches to list, by where the user stands with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    #[default]
    Everything,
    /// What the user has not watched to the end. For a series: one with such an episode.
    Unplayed,
    Favorites,
}

/// What a library's items can be narrowed down by: what occurs among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    /// By name, as the server orders them.
    pub genres: Vec<String>,
    /// The latest first.
    pub years: Vec<i32>,
}

/// What to list. The default lists the direct children of nothing, so set at least `parent` or
/// `recursive`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemQuery {
    /// A library or folder to look in.
    pub parent: Option<ItemId>,
    /// Only these items; empty means no such limit. The server answers in its own order.
    pub ids: Vec<ItemId>,
    /// Only these kinds; empty means every kind.
    pub kinds: Vec<ItemKind>,
    /// Look in subfolders too, e.g. all episodes of a series.
    pub recursive: bool,
    pub search: Option<String>,
    pub only: Only,
    /// Only what is of this genre, by the name the server lists it under.
    pub genre: Option<String>,
    /// Only what is of this year.
    pub year: Option<i32>,
    /// Only what this person had a part in.
    pub person: Option<ItemId>,
    /// Only what sorts before this by name, whatever its case. `Page::total` is then how many
    /// do: the place, in the whole listing ordered by name, of the first that does not.
    pub name_before: Option<String>,
    pub sort: Option<SortBy>,
    pub descending: bool,
    pub start: usize,
    pub limit: Option<usize>,
}

impl Jellyfin {
    /// One page of the items matching `query`, for the signed-in user.
    pub async fn items(&self, query: &ItemQuery) -> Result<Page<MediaItem>> {
        let mut request = self
            .api
            .get_items()
            .user_id(self.user_id()?)
            .recursive(query.recursive)
            .start_index(clamp(query.start))
            .enable_total_record_count(true)
            // Not sent by default.
            .fields(vec![types::ItemFields::Overview]);
        if let Some(parent) = &query.parent {
            request = request.parent_id(parse_id(parent)?);
        }
        if !query.ids.is_empty() {
            request = request.ids(query.ids.iter().map(parse_id).collect::<Result<Vec<_>>>()?);
        }
        let kinds: Vec<types::BaseItemKind> = query
            .kinds
            .iter()
            .filter_map(|kind| to_api_kind(*kind))
            .collect();
        if !kinds.is_empty() {
            request = request.include_item_types(kinds);
        }
        if let Some(search) = &query.search {
            request = request.search_term(search.clone());
        }
        match query.only {
            Only::Everything => {}
            Only::Unplayed => request = request.filters(vec![types::ItemFilter::IsUnplayed]),
            Only::Favorites => request = request.filters(vec![types::ItemFilter::IsFavorite]),
        }
        if let Some(genre) = &query.genre {
            request = request.genres(vec![genre.clone()]);
        }
        if let Some(year) = query.year {
            request = request.years(vec![year]);
        }
        if let Some(person) = &query.person {
            request = request.person_ids(vec![parse_id(person)?]);
        }
        if let Some(name) = &query.name_before {
            request = request.name_less_than(name.clone());
        }
        if let Some(sort) = query.sort {
            let order = if query.descending {
                types::SortOrder::Descending
            } else {
                types::SortOrder::Ascending
            };
            request = request
                .sort_by(vec![to_api_sort(sort)])
                .sort_order(vec![order]);
        }
        if let Some(limit) = query.limit {
            request = request.limit(clamp(limit));
        }

        let answer = request.send().await?.into_inner();
        let items: Vec<MediaItem> = answer.items.into_iter().filter_map(media_item).collect();
        Ok(Page {
            start: answer
                .start_index
                .and_then(|start| usize::try_from(start).ok())
                .unwrap_or(query.start),
            total: answer
                .total_record_count
                .and_then(|total| usize::try_from(total).ok())
                .unwrap_or(items.len()),
            items,
        })
    }
}

impl Jellyfin {
    /// The server's folder for playlists, where it holds none that this user may see:
    /// something for a program to leave out of what it shows. `None` where the server
    /// lists no such folder, or something is in it. The folder is asked itself: the count
    /// a server gives beside a folder has not always been one.
    pub async fn empty_playlists_folder(&self) -> Result<Option<ItemId>> {
        let user = self.user_id()?;
        let top = self.api.get_items().user_id(user).send().await?;
        let playlists = Some(types::CollectionType::Playlists);
        let mut top = top.into_inner().items.into_iter();
        let folder = top.find(|item| item.collection_type == playlists);
        let Some(id) = folder.and_then(|folder| folder.id) else {
            return Ok(None);
        };
        let inside = self
            .api
            .get_items()
            .user_id(user)
            .parent_id(id)
            .limit(0)
            .enable_total_record_count(true)
            .send()
            .await?
            .into_inner();
        Ok((inside.total_record_count == Some(0)).then(|| item_id(id)))
    }

    /// The genres and the years that occur in a library or folder (`GetQueryFiltersLegacy`:
    /// one answer for both).
    pub async fn filters(&self, parent: &ItemId) -> Result<Filters> {
        let answer = self
            .api
            .get_query_filters_legacy()
            .user_id(self.user_id()?)
            .parent_id(parse_id(parent)?)
            .send()
            .await?
            .into_inner();
        let mut years = answer.years.unwrap_or_default();
        years.sort_unstable_by(|a, b| b.cmp(a));
        Ok(Filters {
            genres: answer.genres.unwrap_or_default(),
            years,
        })
    }

    /// The videos the user left in the middle, the most recently watched first: the server's
    /// "continue watching".
    pub async fn resume_items(&self, limit: usize) -> Result<Vec<MediaItem>> {
        let answer = self
            .api
            .get_resume_items()
            .user_id(self.user_id()?)
            .media_types(vec![types::MediaType::Video])
            .fields(vec![types::ItemFields::Overview])
            .limit(clamp(limit))
            .send()
            .await?
            .into_inner();
        Ok(answer.items.into_iter().filter_map(media_item).collect())
    }

    /// One item with what a listing leaves out: its genres, its people, how it is rated.
    pub async fn details(&self, item: &ItemId) -> Result<Details> {
        let mut dto = self
            .api
            .get_item()
            .item_id(parse_id(item)?)
            .user_id(self.user_id()?)
            .send()
            .await?
            .into_inner();
        let people = dto.people.take().unwrap_or_default();
        let studios = dto.studios.take().unwrap_or_default();
        let streams = dto.media_streams.take().unwrap_or_default();
        let languages = |kind: types::MediaStreamType| {
            let mut said: Vec<String> = Vec::new();
            let of_kind = streams.iter().filter(|stream| stream.type_ == Some(kind));
            for language in of_kind.filter_map(|stream| stream.language.clone()) {
                if !language.is_empty() && !said.contains(&language) {
                    said.push(language);
                }
            }
            said
        };
        let picture = streams
            .iter()
            .find(|stream| stream.type_ == Some(types::MediaStreamType::Video))
            .and_then(|stream| {
                Some(PictureFacts {
                    width: u32::try_from(stream.width?).ok()?,
                    height: u32::try_from(stream.height?).ok()?,
                    range: stream.video_range_type.and_then(range).map(str::to_owned),
                })
            });
        Ok(Details {
            studios: studios
                .into_iter()
                .filter_map(|studio| studio.name)
                .collect(),
            picture,
            audio_languages: languages(types::MediaStreamType::Audio),
            subtitle_languages: languages(types::MediaStreamType::Subtitle),
            tagline: dto
                .taglines
                .take()
                .and_then(|lines| lines.into_iter().find(|line| !line.is_empty())),
            genres: dto.genres.take().unwrap_or_default(),
            community_rating: dto.community_rating,
            official_rating: dto
                .official_rating
                .take()
                .filter(|rating| !rating.is_empty()),
            people: people.into_iter().filter_map(person).collect(),
            item: media_item(dto).ok_or_else(|| {
                Error::Invalid("the server described an item without an id".into())
            })?,
        })
    }

    /// The stretches of an item that the server knows as its intro, its credits and the
    /// like, in the order they come. A server knows of them only through a plugin that
    /// finds them, so mostly there are none.
    pub async fn segments(&self, item: &ItemId) -> Result<Vec<Segment>> {
        let answer = self
            .api
            .get_item_segments()
            .item_id(parse_id(item)?)
            .send()
            .await?
            .into_inner();
        let mut segments: Vec<Segment> = answer.items.iter().filter_map(segment).collect();
        segments.sort_by_key(|segment| segment.start);
        Ok(segments)
    }

    /// What the server finds to be like an item, the most alike first.
    pub async fn similar(&self, item: &ItemId, limit: usize) -> Result<Vec<MediaItem>> {
        let answer = self
            .api
            .get_similar_items()
            .item_id(parse_id(item)?)
            .user_id(self.user_id()?)
            .limit(clamp(limit))
            .send()
            .await?
            .into_inner();
        Ok(answer.items.into_iter().filter_map(media_item).collect())
    }

    /// What was added to a library most recently, newest first. Episodes added together come
    /// as their series.
    pub async fn latest(&self, library: &ItemId, limit: usize) -> Result<Vec<MediaItem>> {
        let answer = self
            .api
            .get_latest_media()
            .user_id(self.user_id()?)
            .parent_id(parse_id(library)?)
            .fields(vec![types::ItemFields::Overview])
            .limit(clamp(limit))
            .send()
            .await?
            .into_inner();
        Ok(answer.into_iter().filter_map(media_item).collect())
    }

    /// What `item` is in, from the nearest out: an episode's season and its series, then
    /// the library that holds it, by the id the library is listed under.
    pub async fn within(&self, item: &ItemId) -> Result<Vec<ItemId>> {
        let answer = self
            .api
            .get_ancestors()
            .item_id(parse_id(item)?)
            .user_id(self.user_id()?)
            .send()
            .await?
            .into_inner();
        let ids = answer.into_iter().filter_map(|above| above.id);
        Ok(ids.map(item_id).collect())
    }

    /// For each series the user is part of the way through, the episode that comes next.
    pub async fn next_up(&self, limit: usize) -> Result<Vec<MediaItem>> {
        let answer = self
            .api
            .get_next_up()
            .user_id(self.user_id()?)
            // What was left in the middle is in the other list.
            .enable_resumable(false)
            .fields(vec![types::ItemFields::Overview])
            .limit(clamp(limit))
            .send()
            .await?
            .into_inner();
        Ok(answer.items.into_iter().filter_map(media_item).collect())
    }

    /// The episode of one series that comes next for the user: the one left in the
    /// middle, the one after the last that was seen, or the first while none was. None for
    /// a series seen to its end.
    pub async fn next_in(&self, series: &ItemId) -> Result<Option<MediaItem>> {
        let answer = self
            .api
            .get_next_up()
            .user_id(self.user_id()?)
            .series_id(parse_id(series)?)
            .limit(clamp(1))
            .send()
            .await?
            .into_inner();
        Ok(answer.items.into_iter().find_map(media_item))
    }
}

/// What a range of light wider than the ordinary is called.
fn range(kind: types::VideoRangeType) -> Option<&'static str> {
    use types::VideoRangeType as Range;
    match kind {
        Range::Hdr10 => Some("HDR10"),
        Range::Hdr10Plus => Some("HDR10+"),
        Range::Hlg => Some("HLG"),
        Range::Dovi
        | Range::DoviWithHdr10
        | Range::DoviWithHlg
        | Range::DoviWithSdr
        | Range::DoviWithEl
        | Range::DoviWithHdr10Plus
        | Range::DoviWithElhdr10Plus => Some("Dolby Vision"),
        _ => None,
    }
}

fn user_data(dto: types::UserItemDataDto) -> UserData {
    UserData {
        played: dto.played.unwrap_or(false),
        favorite: dto.is_favorite.unwrap_or(false),
        resume_position: dto.playback_position_ticks.map(ticks).unwrap_or_default(),
    }
}

impl Jellyfin {
    /// Marks an item as watched or as not watched, for the signed-in user. A folder takes
    /// everything in it along. Returns what the server then has for the item.
    pub async fn set_played(&self, item: &ItemId, played: bool) -> Result<UserData> {
        let (user, item) = (self.user_id()?, parse_id(item)?);
        let answer = if played {
            let marking = self.api.mark_played_item().user_id(user).item_id(item);
            marking.send().await?.into_inner()
        } else {
            let marking = self.api.mark_unplayed_item().user_id(user).item_id(item);
            marking.send().await?.into_inner()
        };
        Ok(user_data(answer))
    }

    /// Makes an item one of the signed-in user's favourites, or takes it from them.
    pub async fn set_favorite(&self, item: &ItemId, favorite: bool) -> Result<UserData> {
        let (user, item) = (self.user_id()?, parse_id(item)?);
        let answer = if favorite {
            let marking = self.api.mark_favorite_item().user_id(user).item_id(item);
            marking.send().await?.into_inner()
        } else {
            let marking = self.api.unmark_favorite_item().user_id(user).item_id(item);
            marking.send().await?.into_inner()
        };
        Ok(user_data(answer))
    }
}

fn clamp(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Item ids are GUIDs on the wire; the rest of the app treats them as opaque text.
pub(crate) fn parse_id(id: &ItemId) -> Result<Uuid> {
    Uuid::parse_str(&id.0).map_err(|_| Error::invalid(format!("item id {:?}", id.0)))
}

pub(crate) fn item_id(id: Uuid) -> ItemId {
    ItemId(id.simple().to_string())
}

/// Jellyfin counts time in ticks of 100 nanoseconds.
/// A segment of a kind there is a name for, that ends after it starts.
fn segment(dto: &types::MediaSegmentDto) -> Option<Segment> {
    use types::MediaSegmentType as Type;
    let kind = match dto.type_? {
        Type::Intro => SegmentKind::Intro,
        Type::Outro => SegmentKind::Outro,
        Type::Recap => SegmentKind::Recap,
        Type::Preview => SegmentKind::Preview,
        Type::Commercial => SegmentKind::Commercial,
        Type::Unknown | Type::Unrecognized => return None,
    };
    let (start, end) = (ticks(dto.start_ticks?), ticks(dto.end_ticks?));
    (end > start).then_some(Segment { kind, start, end })
}

pub(crate) fn ticks(ticks: i64) -> Duration {
    Duration::from_nanos(u64::try_from(ticks).unwrap_or(0).saturating_mul(100))
}

fn to_api_sort(sort: SortBy) -> types::ItemSortBy {
    match sort {
        SortBy::Name => types::ItemSortBy::SortName,
        SortBy::DateAdded => types::ItemSortBy::DateCreated,
        SortBy::PremiereDate => types::ItemSortBy::PremiereDate,
        SortBy::CommunityRating => types::ItemSortBy::CommunityRating,
        SortBy::Random => types::ItemSortBy::Random,
    }
}

fn to_api_kind(kind: ItemKind) -> Option<types::BaseItemKind> {
    Some(match kind {
        ItemKind::Movie => types::BaseItemKind::Movie,
        ItemKind::Series => types::BaseItemKind::Series,
        ItemKind::Season => types::BaseItemKind::Season,
        ItemKind::Episode => types::BaseItemKind::Episode,
        ItemKind::Audio => types::BaseItemKind::Audio,
        ItemKind::MusicAlbum => types::BaseItemKind::MusicAlbum,
        ItemKind::MusicArtist => types::BaseItemKind::MusicArtist,
        ItemKind::Playlist => types::BaseItemKind::Playlist,
        ItemKind::Collection => types::BaseItemKind::BoxSet,
        ItemKind::Folder => types::BaseItemKind::Folder,
        ItemKind::Person => types::BaseItemKind::Person,
        ItemKind::Other => return None,
    })
}

fn from_api_kind(kind: Option<types::BaseItemKind>) -> ItemKind {
    match kind {
        Some(types::BaseItemKind::Movie) => ItemKind::Movie,
        Some(types::BaseItemKind::Series) => ItemKind::Series,
        Some(types::BaseItemKind::Season) => ItemKind::Season,
        Some(types::BaseItemKind::Episode) => ItemKind::Episode,
        Some(types::BaseItemKind::Audio) => ItemKind::Audio,
        Some(types::BaseItemKind::MusicAlbum) => ItemKind::MusicAlbum,
        Some(types::BaseItemKind::MusicArtist) => ItemKind::MusicArtist,
        Some(types::BaseItemKind::Playlist) => ItemKind::Playlist,
        Some(types::BaseItemKind::BoxSet) => ItemKind::Collection,
        Some(types::BaseItemKind::Folder | types::BaseItemKind::CollectionFolder) => {
            ItemKind::Folder
        }
        Some(types::BaseItemKind::Person) => ItemKind::Person,
        _ => ItemKind::Other,
    }
}

/// `None` for someone without a name. A part that is empty, as a director's is, is none.
fn person(dto: types::BaseItemPerson) -> Option<Person> {
    let id = dto.id.map(item_id);
    let mut blurs = dto.image_blur_hashes;
    // A picture is asked for by whom it is of, so nobody without an id has one.
    let image = id
        .clone()
        .zip(dto.primary_image_tag)
        .map(|(item, tag)| ItemImage {
            item,
            blurhash: blurs
                .as_mut()
                .and_then(|blurs| blurs.primary.remove(&tag))
                .flatten(),
            tag,
        });
    Some(Person {
        id,
        image,
        name: dto.name.filter(|name| !name.is_empty())?,
        kind: match dto.type_ {
            Some(types::PersonKind::Actor | types::PersonKind::GuestStar) => PersonKind::Actor,
            Some(types::PersonKind::Director) => PersonKind::Director,
            Some(types::PersonKind::Writer) => PersonKind::Writer,
            _ => PersonKind::Other,
        },
        role: dto.role.filter(|role| !role.is_empty()),
    })
}

/// `None` for an entry without an id, which nothing could be done with.
pub(crate) fn media_item(dto: types::BaseItemDto) -> Option<MediaItem> {
    let user = dto.user_data;
    // A picture's blur hash is listed under the picture's tag, per kind of picture.
    let mut blurs = dto.image_blur_hashes;
    let id = item_id(dto.id?);
    let image =
        |of: ItemId, tag: Option<String>, blurs: Option<&mut HashMap<String, Option<String>>>| {
            tag.map(|tag| ItemImage {
                item: of,
                blurhash: blurs.and_then(|blurs| blurs.remove(&tag)).flatten(),
                tag,
            })
        };
    // Its own picture, or its series' for what has none: seasons, mostly. The series' blur
    // hash is listed with this item's, under the series' tag.
    let own = dto
        .image_tags
        .and_then(|mut tags| tags.remove("Primary"))
        .flatten()
        .map(|tag| (id.clone(), tag));
    let of_series = dto.series_id.map(item_id).zip(dto.series_primary_image_tag);
    let (primary_of, primary) = own.or(of_series).unzip();
    let backdrop = dto
        .backdrop_image_tags
        .and_then(|tags| tags.into_iter().next());
    Some(MediaItem {
        name: dto.name.unwrap_or_default(),
        kind: from_api_kind(dto.type_),
        is_folder: dto.is_folder.unwrap_or(false),
        playable: match dto.media_type {
            Some(types::MediaType::Video) => Some(MediaKind::Video),
            Some(types::MediaType::Audio) => Some(MediaKind::Audio),
            _ => None,
        },
        production_year: dto.production_year,
        runtime: dto.run_time_ticks.map(ticks),
        overview: dto.overview,
        series_name: dto.series_name,
        index_number: dto.index_number,
        parent_index_number: dto.parent_index_number,
        series: dto.series_id.map(item_id),
        user_data: user.map(user_data).unwrap_or_default(),
        primary_image: image(
            primary_of.unwrap_or_else(|| id.clone()),
            primary,
            blurs.as_mut().map(|blurs| &mut blurs.primary),
        ),
        backdrop_image: image(
            id.clone(),
            backdrop,
            blurs.as_mut().map(|blurs| &mut blurs.backdrop),
        ),
        id,
    })
}

pub(crate) fn library(dto: types::BaseItemDto) -> Option<Library> {
    Some(Library {
        id: item_id(dto.id?),
        name: dto.name.unwrap_or_default(),
        kind: match dto.collection_type {
            Some(types::CollectionType::Movies) => LibraryKind::Movies,
            Some(types::CollectionType::Tvshows) => LibraryKind::Shows,
            Some(types::CollectionType::Music) => LibraryKind::Music,
            Some(types::CollectionType::Playlists) => LibraryKind::Playlists,
            Some(types::CollectionType::Boxsets) => LibraryKind::Collections,
            _ => LibraryKind::Other,
        },
    })
}
