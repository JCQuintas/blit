//! What the server has, as grids of pictures to walk through: at home, what there is to go on
//! with and the libraries; from there down through whatever opens (a library, a series, a
//! season) to what plays.

use crate::{
    kept,
    keyboard::{Keyboard, Typed},
    server::{Connection, Mark},
};
use app::field::{Changed, TextField};
use app::theme;
use app::{Icon, legend, pad, size, size::sized};
use domain::{
    Details, ImageKind, ItemId, ItemImage, ItemKind, MediaItem, MediaKind, Person, PersonKind,
    UserData,
};
use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Image, ImageFormat,
    KeyBinding, KeyDownEvent, MouseButton, NavigationDirection, ObjectFit, ScrollHandle,
    ScrollStrategy, Stateful, Task, UniformListScrollHandle, Window, actions, div, img, prelude::*,
    px, relative, rgb, rgba, uniform_list,
};
use images::{ImageRequest, Images, blurhash};
use jellyfin::{ItemQuery, Only, SortBy};
use platform::storage::KvStore;
use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    ops::Range,
    pin::Pin,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

actions!(
    browse,
    [
        MoveLeft,
        MoveRight,
        MoveUp,
        MoveDown,
        Open,
        Back,
        ToggleWatched,
        ToggleFavourite,
        SignOut,
        SwitchUser,
        Search,
        OpenFromStart,
        ChangeOrder,
        ChangeShown,
        About,
        ChooseGenre,
        ChooseYear,
        ChooseLetter,
        First,
        Last,
        PageUp,
        PageDown,
        Options,
        Keys
    ]
);

/// The key context of the grid.
const CONTEXT: &str = "Browse";
/// The key context of the grid while it is searched: what is typed is the search, so the keys
/// that are letters elsewhere do nothing else here.
const SEARCHING: &str = "BrowseSearch";
/// What the search's field shows while nothing is typed.
const SEARCH_LIKE: &str = "Part of a name";
/// How long nothing has to be typed before the server is asked.
const SEARCH_PAUSE: Duration = Duration::from_millis(300);
/// The key context of the grid while the board of keys is on screen for a search: no
/// bindings, every key is for the board or is typed (`keyboard`).
const TYPING: &str = "BrowseTyping";
/// The key context of the grid while a list to pick from is open over it: the keys are the
/// list's.
const CHOOSING: &str = "BrowseChoice";
/// How high a row of such a list is, and how many show at once.
const CHOICE_ROW: f32 = 30.;
const CHOICE_ROWS: usize = 12;

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", MoveLeft, context),
        KeyBinding::new("right", MoveRight, context),
        KeyBinding::new("up", MoveUp, context),
        KeyBinding::new("down", MoveDown, context),
        KeyBinding::new("enter", Open, context),
        KeyBinding::new("shift-enter", OpenFromStart, context),
        KeyBinding::new("escape", Back, context),
        KeyBinding::new("backspace", Back, context),
        KeyBinding::new("w", ToggleWatched, context),
        KeyBinding::new("f", ToggleFavourite, context),
        KeyBinding::new("ctrl-shift-o", SignOut, context),
        KeyBinding::new("ctrl-shift-s", SwitchUser, context),
        KeyBinding::new("/", Search, context),
        KeyBinding::new(legend::KEY, legend::ShowKeys, context),
        KeyBinding::new("o", ChangeOrder, context),
        KeyBinding::new("u", ChangeShown, context),
        KeyBinding::new("g", ChooseGenre, context),
        KeyBinding::new("y", ChooseYear, context),
        KeyBinding::new("j", ChooseLetter, context),
        KeyBinding::new("home", First, context),
        KeyBinding::new("end", Last, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        // A controller's buttons (`app::pad`); its ways to move are the arrow keys. What has
        // no button of its own is in the list the start button opens.
        KeyBinding::new("padaccept", Open, context),
        KeyBinding::new("padback", Back, context),
        KeyBinding::new("padwest", ToggleWatched, context),
        KeyBinding::new("padnorth", About, context),
        KeyBinding::new("padls", ToggleFavourite, context),
        KeyBinding::new("padrs", ChooseLetter, context),
        KeyBinding::new("padselect", Search, context),
        KeyBinding::new("padstart", Options, context),
        KeyBinding::new("m", Options, context),
        KeyBinding::new("padlb", PageUp, context),
        KeyBinding::new("padrb", PageDown, context),
        KeyBinding::new("padlt", First, context),
        KeyBinding::new("padrt", Last, context),
        KeyBinding::new("i", About, context),
        KeyBinding::new("alt-enter", About, context),
    ]);
    let searching = Some(SEARCHING);
    cx.bind_keys([
        KeyBinding::new("left", MoveLeft, searching),
        KeyBinding::new("right", MoveRight, searching),
        KeyBinding::new("up", MoveUp, searching),
        KeyBinding::new("down", MoveDown, searching),
        KeyBinding::new("enter", Open, searching),
        KeyBinding::new("shift-enter", OpenFromStart, searching),
        KeyBinding::new("alt-enter", About, searching),
        KeyBinding::new("escape", Back, searching),
        KeyBinding::new("home", First, searching),
        KeyBinding::new("end", Last, searching),
        KeyBinding::new("pageup", PageUp, searching),
        KeyBinding::new("pagedown", PageDown, searching),
        KeyBinding::new("padaccept", Open, searching),
        KeyBinding::new("padback", Back, searching),
        KeyBinding::new("padnorth", About, searching),
        // The board of keys again, to go on typing.
        KeyBinding::new("padwest", Keys, searching),
        KeyBinding::new("padlb", PageUp, searching),
        KeyBinding::new("padrb", PageDown, searching),
        KeyBinding::new("padlt", First, searching),
        KeyBinding::new("padrt", Last, searching),
    ]);
    let choosing = Some(CHOOSING);
    cx.bind_keys([
        KeyBinding::new("up", MoveUp, choosing),
        KeyBinding::new("down", MoveDown, choosing),
        KeyBinding::new("left", MoveLeft, choosing),
        KeyBinding::new("right", MoveRight, choosing),
        KeyBinding::new("enter", Open, choosing),
        KeyBinding::new("escape", Back, choosing),
        KeyBinding::new("backspace", Back, choosing),
        KeyBinding::new("home", First, choosing),
        KeyBinding::new("end", Last, choosing),
        KeyBinding::new("pageup", PageUp, choosing),
        KeyBinding::new("pagedown", PageDown, choosing),
        KeyBinding::new("padaccept", Open, choosing),
        KeyBinding::new("padback", Back, choosing),
        KeyBinding::new("padstart", Back, choosing),
        KeyBinding::new("padlb", PageUp, choosing),
        KeyBinding::new("padrb", PageDown, choosing),
        KeyBinding::new("padlt", First, choosing),
        KeyBinding::new("padrt", Last, choosing),
    ]);
}

/// The size of a card's picture, in pixels before the display's scale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    width: f32,
    height: f32,
}

/// Two wide to three high, as posters are.
const POSTER: Shape = Shape {
    width: 150.,
    height: 225.,
};
/// Sixteen to nine, as stills from an episode, backdrops and a library's picture are.
const WIDE: Shape = Shape {
    width: 240.,
    height: 135.,
};

impl Shape {
    /// The shape that suits what a folder holds, going by its first item.
    fn of(items: &[MediaItem]) -> Self {
        match items.first() {
            Some(item) if item.kind == ItemKind::Episode => WIDE,
            _ => POSTER,
        }
    }

    /// How high a row of cards is that are `wider` times as big as the shape says.
    fn row_height(self, wider: f32) -> f32 {
        self.height * wider + 6. + NAME_HEIGHT + GAP
    }

    /// How many times as big the cards of a row of `columns` are drawn in a window `width`
    /// wide, so that the row ends as far from the right edge as it begins from the left.
    fn wider(self, width: f32, columns: usize) -> f32 {
        let gaps = columns.saturating_sub(1) as f32 * GAP;
        ((width - 2. * EDGE - gaps) / columns.max(1) as f32 / self.width).max(1.)
    }

    /// How many cards fit side by side in a window `width` wide. Never none.
    fn columns(self, width: f32) -> usize {
        (((width - 2. * EDGE + GAP) / (self.width + GAP)).floor() as usize).max(1)
    }
}

/// Room for two lines of a name, each this high.
const NAME_HEIGHT: f32 = 2. * NAME_LINE;
const NAME_LINE: f32 = 20.;
const GAP: f32 = 16.;
const EDGE: f32 = 24.;

/// A window less wide than this has no room at the top for a library's choices.
const NARROW: f32 = 640.;

/// How many items are asked for at a time.
const PAGE: usize = 100;
/// How many decoded pictures stay in memory once the grid has moved on from them. A poster at
/// twice a card's size is most of a megabyte decoded; this many are about three screens.
const KEPT_PICTURES: usize = 150;

/// Which pictures to let go of so that `keep` stay: the ones not shown for longest.
fn stale<Key>(mut shown: Vec<(Key, u64)>, keep: usize) -> Vec<Key> {
    let excess = shown.len().saturating_sub(keep);
    shown.sort_by_key(|(_, when)| *when);
    shown.into_iter().take(excess).map(|(key, _)| key).collect()
}

/// What kind of picture file this is, from how it starts.
fn format(picture: &[u8]) -> Option<ImageFormat> {
    match picture {
        [0xff, 0xd8, 0xff, ..] => Some(ImageFormat::Jpeg),
        [0x89, b'P', b'N', b'G', ..] => Some(ImageFormat::Png),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some(ImageFormat::Webp),
        [b'G', b'I', b'F', b'8', ..] => Some(ImageFormat::Gif),
        [b'B', b'M', ..] => Some(ImageFormat::Bmp),
        _ => None,
    }
}

/// What a card says under its picture. Inside its season an episode goes by its number; away
/// from it (`home`), by its series and where in it the episode is.
fn label(item: &MediaItem, home: bool) -> String {
    let number = |number: Option<i32>| number.map_or_else(|| "?".to_owned(), |n| n.to_string());
    match (item.kind, &item.series_name) {
        (ItemKind::Episode, Some(series)) if home => format!(
            "{series}\nS{}:E{} · {}",
            number(item.parent_index_number),
            number(item.index_number),
            item.name
        ),
        (ItemKind::Episode, _) if item.index_number.is_some() => {
            format!("{}. {}", number(item.index_number), item.name)
        }
        // Somebody on a page about what they had a part in: the part goes under the name.
        (ItemKind::Person, _) => match &item.overview {
            Some(part) => format!("{}\n{part}", item.name),
            None => item.name.clone(),
        },
        _ => item.name.clone(),
    }
}

/// How far through an item the user is, from 0 to 1, if they are somewhere in the middle.
fn progress(item: &MediaItem) -> Option<f32> {
    let (at, of) = (item.user_data.resume_position, item.runtime?);
    (!at.is_zero() && !of.is_zero()).then(|| (at.as_secs_f32() / of.as_secs_f32()).clamp(0., 1.))
}

/// What an item's marks are once `mark` is turned on or off, as far as can be known before
/// the server says: watching to the end, or taking that back, also forgets where one was.
fn marked(mut data: UserData, mark: Mark, on: bool) -> UserData {
    match mark {
        Mark::Watched => {
            data.played = on;
            data.resume_position = std::time::Duration::ZERO;
        }
        Mark::Favourite => data.favorite = on,
    }
    data
}

/// The picture for an item's card. A wide card takes the backdrop of what has one, a poster
/// being the wrong shape for it; a still from an episode is wide already.
fn picture_of(item: &MediaItem, shape: Shape) -> Option<(&ItemImage, ImageKind)> {
    let backdrop = item
        .backdrop_image
        .as_ref()
        .filter(|_| shape == WIDE && item.kind != ItemKind::Episode);
    backdrop
        .map(|backdrop| (backdrop, ImageKind::Backdrop))
        .or(item
            .primary_image
            .as_ref()
            .map(|primary| (primary, ImageKind::Primary)))
}

/// The cards as they are laid out: each section's in rows of `columns`. Sections are given by
/// how many cards they have; what comes back is which cards each row holds.
fn rows(sections: &[usize], columns: usize) -> Vec<Range<usize>> {
    let mut rows = Vec::new();
    let mut first = 0;
    for count in sections {
        let end = first + count;
        while first < end {
            let next = (first + columns).min(end);
            rows.push(first..next);
            first = next;
        }
    }
    rows
}

/// Where up or down from `selected` lands: in the same column of the row above or below, or
/// on that row's last card if it is shorter. `None` at the edge.
fn vertical(rows: &[Range<usize>], selected: usize, down: bool) -> Option<usize> {
    let row = rows.iter().position(|row| row.contains(&selected))?;
    let column = selected - rows[row].start;
    let target = rows.get(if down { row + 1 } else { row.checked_sub(1)? })?;
    Some((target.start + column).min(target.end - 1))
}

type Fetching = Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>;
type Fetch = Box<dyn Fn(ImageRequest) -> Fetching>;

/// Which picture: the item it belongs to, which of its pictures, and its tag. Two seasons
/// showing their series' picture show the same one.
type PictureKey = (ItemId, ImageKind, String);

/// A card's picture, in its two stages.
struct Picture {
    /// The blur the server sent with the item, shown until the picture is there.
    blur: Option<Arc<Image>>,
    loaded: Option<Arc<Image>>,
    /// When it was last on screen, by the grid's count of what it has shown.
    shown: u64,
    /// Dropped with the picture, which stops a fetch nobody waits for any more.
    _fetching: Task<()>,
}

/// One place in the server's tree: what is there, and where the user is among it.
struct Level {
    /// What it goes by in the path at the top.
    name: String,
    /// The folder whose contents these are. `None` at home, where the libraries are.
    parent: Option<ItemId>,
    /// For a level that is a search: what is searched for. Its items are what was found
    /// anywhere on the server.
    search: Option<String>,
    items: Vec<MediaItem>,
    /// How many the server says there are; `None` until it has answered.
    total: Option<usize>,
    problem: Option<String>,
    /// What is here is a library's or a folder's, shown in the order the user chose. Seasons
    /// and episodes are not: they come in their own order.
    sortable: bool,
    /// Only what is of this genre is shown, and of this year: for this library, until it is
    /// left.
    genre: Option<String>,
    year: Option<i32>,
    /// What is here is what this person had a part in, wherever on the server it is.
    person: Option<ItemId>,
    /// What is here is a playlist: it comes in the order somebody gave it, and what is picked
    /// brings along what follows it there.
    playlist: bool,
    /// This is a page about one item: the item is the first card, then come its people, and
    /// then what the server finds to be like it.
    about: Option<ItemId>,
    /// What the page says, once the server has answered.
    details: Option<Details>,
    /// Where a page is scrolled to.
    page_scroll: ScrollHandle,
    /// Which card is selected, counting all the level's cards as they are laid out.
    selected: usize,
    /// The user has moved the selection or picked something here. Until then the selection is
    /// on the first card, whatever arrives before it.
    moved: bool,
    scroll: UniformListScrollHandle,
    /// Dropped with the level, which stops asking for what nobody looks at any more.
    loading: Task<()>,
}

impl Level {
    fn new(name: String, parent: Option<ItemId>) -> Self {
        Self {
            name,
            parent,
            search: None,
            items: Vec::new(),
            total: None,
            problem: None,
            sortable: false,
            genre: None,
            year: None,
            person: None,
            playlist: false,
            about: None,
            details: None,
            page_scroll: ScrollHandle::new(),
            selected: 0,
            moved: false,
            scroll: UniformListScrollHandle::default(),
            loading: Task::ready(()),
        }
    }
}

/// How many of an item's people get a card on its page; the lines of names have them all.
const PEOPLE: usize = 12;

/// A card for somebody on a page: their picture, their name, and their part where a card
/// keeps what is said about an item. `None` for somebody the server gave no id, about whom
/// nothing could be asked.
fn person_card(person: &Person) -> Option<MediaItem> {
    let part = match (person.kind, &person.role) {
        (PersonKind::Actor, Some(role)) => Some(format!("as {role}")),
        (PersonKind::Director, _) => Some("Director".to_owned()),
        (PersonKind::Writer, _) => Some("Writer".to_owned()),
        _ => None,
    };
    Some(MediaItem {
        id: person.id.clone()?,
        name: person.name.clone(),
        kind: ItemKind::Person,
        is_folder: false,
        playable: None,
        production_year: None,
        runtime: None,
        overview: part,
        series_name: None,
        index_number: None,
        parent_index_number: None,
        series: None,
        user_data: UserData::default(),
        primary_image: person.image.clone(),
        backdrop_image: None,
    })
}

/// The cards of a page: the item, the first of its people, each of them once (by the first
/// part the server lists them with), and what is like the item.
fn page_cards(details: &Details, alike: Vec<MediaItem>) -> Vec<MediaItem> {
    let mut people: Vec<MediaItem> = Vec::new();
    for card in details.people.iter().filter_map(person_card) {
        if people.len() < PEOPLE && people.iter().all(|other| other.id != card.id) {
            people.push(card);
        }
    }
    std::iter::once(details.item.clone())
        .chain(people)
        .chain(alike)
        .collect()
}

/// How long something runs, as one reads it on a page: "45 s", "6 min", "1 h 52 min".
fn length(runtime: Duration) -> String {
    let seconds = runtime.as_secs();
    let minutes = (seconds + 30) / 60;
    match (seconds, minutes) {
        (..60, _) => format!("{seconds} s"),
        (_, ..60) => format!("{minutes} min"),
        _ => format!("{} h {} min", minutes / 60, minutes % 60),
    }
}

/// The line under a page's title: the year, how long, for whom, how good, what kind.
fn facts(details: &Details) -> String {
    let item = &details.item;
    let facts = [
        item.production_year.map(|year| year.to_string()),
        item.runtime.map(length),
        details.official_rating.clone(),
        details
            .community_rating
            .map(|rating| format!("★ {rating:.1}")),
        (!details.genres.is_empty()).then(|| details.genres.join(", ")),
    ];
    facts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// Who is in it and who made it, a line per kind of part.
// ponytail: the first eight of each kind, as names. Pictures and a page per person when
// somebody wants to go from one film to another by who is in them.
fn credits(people: &[Person]) -> Vec<String> {
    [
        ("With", PersonKind::Actor),
        ("Directed by", PersonKind::Director),
        ("Written by", PersonKind::Writer),
    ]
    .into_iter()
    .filter_map(|(lead, kind)| {
        let names: Vec<String> = people
            .iter()
            .filter(|person| person.kind == kind)
            .take(8)
            .map(|person| match &person.role {
                Some(role) => format!("{} ({role})", person.name),
                None => person.name.clone(),
            })
            .collect();
        (!names.is_empty()).then(|| format!("{lead} {}", names.join(", ")))
    })
    .collect()
}

/// One of the things to do with what a page is about: a button there, for a pointer, which
/// has no keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// What enter does on the page's own card: play, go on, or go in.
    Go,
    FromStart,
    Watched,
    Favourite,
}

impl Act {
    /// The key that does the same while the selection is on the page's own card, and the
    /// controller's button; starting over has none of its own on a controller.
    fn press(self) -> (&'static str, Option<pad::Button>) {
        match self {
            Self::Go => ("enter", Some(pad::Button::Accept)),
            Self::FromStart => ("shift-enter", None),
            Self::Watched => ("w", Some(pad::Button::West)),
            Self::Favourite => ("f", Some(pad::Button::LeftStick)),
        }
    }
}

/// The buttons of a page about `item`, each with what it says: first the one enter is for,
/// which says where the user stands with the item. Something that neither opens nor plays
/// here has none for that.
fn page_acts(item: &MediaItem) -> Vec<(Act, String)> {
    let left = item.user_data.resume_position.as_secs();
    let mut acts = Vec::new();
    let plays = item.playable == Some(MediaKind::Video);
    if item.is_folder {
        acts.push((Act::Go, "Open".to_owned()));
    } else if plays && left > 0 {
        let from = format!("Resume from {}:{:02}", left / 60, left % 60);
        acts.push((Act::Go, from));
        acts.push((Act::FromStart, "Play from the start".to_owned()));
    } else if plays && item.user_data.played {
        acts.push((Act::Go, "Play again".to_owned()));
    } else if plays {
        acts.push((Act::Go, "Play".to_owned()));
    }
    let watched = if item.user_data.played {
        "Watched"
    } else {
        "Mark watched"
    };
    let favourite = if item.user_data.favorite {
        "Favourite"
    } else {
        "Add to favourites"
    };
    acts.push((Act::Watched, watched.to_owned()));
    acts.push((Act::Favourite, favourite.to_owned()));
    acts
}

/// What enter does to `item`, in a word for the line of keys: a film plays at once.
fn go_word(item: &MediaItem) -> &'static str {
    let plays = item.playable == Some(MediaKind::Video);
    if item.is_folder || item.kind == ItemKind::Person || !plays {
        "open"
    } else if item.user_data.resume_position.is_zero() {
        "play"
    } else {
        "resume"
    }
}

/// What went wrong while browsing, for whoever looks at the screen: what happened and what
/// to try, in place of the line a log has of it.
fn plainly(problem: &str) -> String {
    let about = |words: &str| problem.contains(words);
    let said = if about("could not reach the server") {
        "The server does not answer. Check that it is running, and that this machine is on \
         its network."
    } else if about("rejected the credentials") {
        "The server no longer takes this sign-in. Sign out and in again, under More."
    } else if about("does not allow") {
        "The server does not let this user do that."
    } else if about("answered with HTTP") || about("could not read the server's answer") {
        "The server gave an answer this could not use. Try again; the server's log may say why."
    } else if about("not found on the server") {
        "The server no longer has this."
    } else {
        problem
    };
    said.to_owned()
}

/// What a controller's buttons do somewhere, and what the keys do there.
type PadSays = Vec<(pad::Button, &'static str)>;
type KeysSay = Vec<(&'static str, &'static str)>;

/// What the user reads for which of a library's items are shown, and what a check prints.
fn shown_label(only: Only) -> &'static str {
    match only {
        Only::Everything => "everything",
        Only::Unplayed => "unwatched",
        Only::Favorites => "favourites",
    }
}

/// What is picked from a list over the grid: a genre or a year to narrow a library's items
/// down by, out of those it has; a letter to go to; or one of the things there is to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// What a library is narrowed down by, each to pick: its rows lead to the lists of
    /// genres, of years and of which items show (docs/decisions/0067).
    Filter,
    Genre,
    Year,
    Letter,
    Options,
    /// Which of a library's items are shown, and in what order.
    Shown,
    Order,
    /// Whether to sign out after all: it costs the password to come back.
    SignOut,
    /// Whether to mark all that something holds as watched (`true`) or as not: every one
    /// of them changes, and how they were before is not known afterwards.
    MarkAll(bool),
}

/// The things there is to do where the user is that a controller has no button for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opt {
    Search,
    Letter,
    /// What the library is narrowed down by: the way to the list of that.
    Filter,
    Order,
    FromStart,
    /// Intros, credits and the like are skipped unasked from here on.
    // ponytail: one choice for every kind of them. A choice for each (credits of a movie
    // can hide a scene) when somebody asks.
    SkipUnasked,
    /// Or offered to skip, as at first.
    SkipAsked,
    /// How big everything is drawn: a row of steps (docs/decisions/0058).
    Size,
    /// What the keys do, said along the bottom from here on, or no longer: where that is
    /// found by somebody who does not know its key (docs/decisions/0067).
    Keys,
    Switch,
    SignOut,
}

impl Opt {
    const ALL: [Self; 11] = [
        Self::Search,
        Self::Letter,
        Self::Filter,
        Self::Order,
        Self::FromStart,
        Self::SkipUnasked,
        Self::SkipAsked,
        Self::Size,
        Self::Keys,
        Self::Switch,
        Self::SignOut,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::Letter => "Go to a letter",
            Self::Filter => "Filter",
            Self::Order => "Sort",
            Self::FromStart => "Play from the start",
            // Each says how it is now, and picking it makes it the other: the one that is
            // so now is the one shown.
            Self::SkipUnasked => "Skip intros automatically: off",
            Self::SkipAsked => "Skip intros automatically: on",
            Self::Size => "Size",
            Self::Keys => "Keyboard shortcuts",
            Self::Switch => "Switch user",
            Self::SignOut => "Sign out",
        }
    }

    /// Which part of the list it is of: a line is drawn between one part and the next.
    fn part(self) -> u8 {
        match self {
            Self::Search => 0,
            Self::Letter | Self::Filter | Self::Order => 1,
            Self::FromStart => 2,
            Self::SkipUnasked | Self::SkipAsked | Self::Size | Self::Keys => 3,
            Self::Switch | Self::SignOut => 4,
        }
    }
}

impl Pick {
    /// What the list's first row says. For a genre or a year it is the row that takes the
    /// limit away, and the library's line while there is none; for letters, where the names
    /// are that begin with none.
    fn first(self) -> &'static str {
        match self {
            // Takes away all that narrows it.
            Self::Filter => "Everything",
            Self::Genre => "any genre",
            Self::Year => "any year",
            Self::Letter => "0–9",
            // Always the first of them.
            Self::Options => Opt::Search.label(),
            Self::Shown => "everything",
            Self::Order => "by name",
            // The first row, where enter is: nothing happens.
            Self::SignOut => "Stay signed in",
            Self::MarkAll(_) => "Leave as it is",
        }
    }

    /// What the list is of, said above its rows.
    fn title(self) -> &'static str {
        match self {
            Self::Filter => "Filter",
            Self::Genre => "Genre",
            Self::Year => "Year",
            Self::Letter => "Go to a letter",
            Self::Options => "More",
            Self::Shown => "Show",
            Self::Order => "Sort",
            Self::SignOut => "Sign out? Coming back takes the password again.",
            Self::MarkAll(true) => "Mark everything in it watched?",
            Self::MarkAll(false) => "Mark everything in it unwatched?",
        }
    }
}

/// What is asked of the server for a library's cards, before the order and the page: all
/// that is in `parent`, or the part of it that `only`, `genre` and `year` leave.
fn listing(
    parent: Option<ItemId>,
    only: Only,
    genre: Option<String>,
    year: Option<i32>,
) -> ItemQuery {
    let narrowed = ItemQuery {
        parent,
        genre,
        year,
        ..ItemQuery::default()
    };
    if only == Only::Everything {
        return narrowed;
    }
    // Only some of it. A 12.4.0 server filters a plain listing by marks as they once were: a
    // favourite is not found, and what was just watched still counts as unwatched. Asked for
    // everything underneath, it goes by the marks as they are, so that is what is asked;
    // naming the kinds keeps folders, seasons and episodes out of the answer.
    // ponytail: movies and series, which is what the libraries here hold.
    ItemQuery {
        recursive: true,
        kinds: vec![ItemKind::Movie, ItemKind::Series],
        only,
        ..narrowed
    }
}

/// A list over the grid, to pick one row of.
struct Choice {
    of: Pick,
    /// The rows after the first: what the library has of it, or the letters. `None` until
    /// the server has said.
    rows: Option<Vec<String>>,
    problem: Option<String>,
    /// The row the keys are on; 0 is the first, which `Pick::first` words.
    selected: usize,
    /// The row of what is chosen now, which gets a tick, where the list is of a choice
    /// that stays made.
    current: Option<usize>,
    /// The rows that begin another part of the list: a line is drawn over each.
    parts: Vec<usize>,
    /// What each row does, in the list of more: as it was when the list was opened. What
    /// there is to do changes under an open list, as when the cards come, and a row has
    /// to do what it says.
    options: Vec<Opt>,
    scroll: UniformListScrollHandle,
    /// Dropped with the list, which stops asking.
    _loading: Task<()>,
}

impl Choice {
    /// Every row by what it says, once the server has answered.
    fn names(&self) -> Option<Vec<String>> {
        let rows = self.rows.as_ref()?;
        let first = std::iter::once(self.of.first().to_owned());
        Some(first.chain(rows.iter().cloned()).collect())
    }
}

/// The row a list starts on, counting the one for "any" as the first: that of what is chosen
/// now, or "any" if nothing is, or the library has none of it any more.
fn row_of(rows: &[String], chosen: Option<&str>) -> usize {
    let at = chosen.and_then(|chosen| rows.iter().position(|row| row == chosen));
    at.map_or(0, |at| at + 1)
}

/// What the row at `selected` stands for: nothing for the first, which is "any".
fn picked(rows: &[String], selected: usize) -> Option<String> {
    rows.get(selected.checked_sub(1)?).cloned()
}

/// The order a library's items are shown in.
// ponytail: one order for every library, each with the direction that suits it. An order per
// library and a way to turn one around when somebody asks for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Name,
    Added,
    Released,
    Rating,
}

/// What the order is kept under among the settings.
const ORDER_KEY: &str = "library-order";
/// And which of the items are shown, by what the user reads for it.
const SHOWN_KEY: &str = "library-shown";
/// And what each library is narrowed down by.
const NARROWED_KEY: &str = "library-narrowed";

/// The choice of which items are shown that a label stands for.
fn shown_from(label: &str) -> Option<Only> {
    [Only::Everything, Only::Unplayed, Only::Favorites]
        .into_iter()
        .find(|only| shown_label(*only) == label)
}

/// The genre and the year a library is narrowed down by.
type Narrowed = (Option<String>, Option<i32>);

/// What is kept of how the libraries are narrowed down: a line for each that is, of its id,
/// the year and the genre, with a tab between.
fn narrowed_text(kept: &HashMap<ItemId, Narrowed>) -> String {
    kept.iter()
        .map(|(id, (genre, year))| {
            let year = year.map_or_else(String::new, |year| year.to_string());
            format!(
                "{}\t{year}\t{}\n",
                id.0,
                genre.as_deref().unwrap_or_default()
            )
        })
        .collect()
}

/// And read back. A line that is not one of those says nothing.
fn narrowed_from(text: &str) -> HashMap<ItemId, Narrowed> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (id, year, genre) = (parts.next()?, parts.next()?, parts.next()?);
            let genre = (!genre.is_empty()).then(|| genre.to_owned());
            Some((ItemId::from(id), (genre, year.parse().ok())))
        })
        .collect()
}

impl Order {
    const ALL: [Self; 4] = [Self::Name, Self::Added, Self::Released, Self::Rating];

    /// What the user reads.
    fn label(self) -> &'static str {
        match self {
            Self::Name => "by name",
            Self::Added => "newest first",
            Self::Released => "latest release first",
            Self::Rating => "best rated first",
        }
    }

    /// What is kept in the settings and printed by a check.
    fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Added => "added",
            Self::Released => "released",
            Self::Rating => "rating",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|order| order.key() == key)
    }

    /// The one after this, round and round.
    fn next(self) -> Self {
        let at = Self::ALL.iter().position(|order| *order == self);
        Self::ALL[(at.unwrap_or(0) + 1) % Self::ALL.len()]
    }

    /// What to ask the server to sort by, and whether from the far end.
    fn query(self) -> (SortBy, bool) {
        match self {
            Self::Name => (SortBy::Name, false),
            Self::Added => (SortBy::DateAdded, true),
            Self::Released => (SortBy::PremiereDate, true),
            Self::Rating => (SortBy::CommunityRating, true),
        }
    }
}

/// What picking `picked` plays among `items` that follow one another, the episodes of its
/// series or a playlist: all of them that play, in their order, starting with the one picked.
/// Alone if it is not among them after all.
fn play_among(items: &[MediaItem], picked: &MediaItem) -> Play {
    let items: Vec<MediaItem> = items
        .iter()
        .filter(|item| item.playable == Some(MediaKind::Video))
        .cloned()
        .collect();
    match items.iter().position(|item| item.id == picked.id) {
        Some(start) => Play { items, start },
        None => Play {
            items: vec![picked.clone()],
            start: 0,
        },
    }
}

/// The user picked something to play: `items[start]`, and the rest of `items` around it in
/// the order they follow one another.
pub(crate) struct Play {
    pub items: Vec<MediaItem>,
    pub start: usize,
}

impl EventEmitter<Play> for Browse {}

/// The user wants out: to leave nothing signed in, or to let somebody else in while this
/// sign-in stays kept, to come back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leave {
    SignOut,
    Switch,
}

impl EventEmitter<Leave> for Browse {}

pub(crate) struct Browse {
    connection: Connection,
    /// `None` when there is nowhere to keep pictures; `trouble` says so.
    images: Option<Rc<Images<Fetch>>>,
    /// Something wrong that is not about one level.
    trouble: Option<String>,
    /// From home down to where the user is. Never empty.
    levels: Vec<Level>,
    /// At home, before the libraries: named rows of what there is to go on with and what is
    /// new, in the order they are shown. A row may be empty, and is not shown then.
    shelves: Vec<(String, Vec<MediaItem>)>,
    /// Replaced when home is asked for again.
    home_loading: Task<()>,
    /// The order libraries are shown in. Kept between runs.
    order: Order,
    /// Which of a library's items are shown. Kept between runs.
    // ponytail: unwatched or favourites, for every library at once.
    only: Only,
    /// The genre and the year each library is narrowed down by, by the library's id. Kept
    /// between runs, and put back on a library as it is opened.
    narrowed: HashMap<ItemId, Narrowed>,
    /// A list to pick a genre or a year from, while it is open.
    choice: Option<Choice>,
    /// The board of keys, while somebody types what to search for with a controller.
    keyboard: Option<Keyboard>,
    /// Where what is searched for is typed. One for every search: it has the text of the
    /// one that is looked at.
    search_field: Entity<TextField>,
    /// The keys are in that field, not on what was found: left and right go through its
    /// text, and no card is lit (docs/decisions/0064).
    in_box: bool,
    /// Where home, which is longer than a window, is scrolled to.
    home_scroll: ScrollHandle,
    /// An episode was picked, and the episodes of its series are being asked for.
    sending_for_series: Task<()>,
    /// Marks the user made that the server has not been told yet, oldest first: the item, the
    /// mark, on or off, and the item's marks before.
    marks_to_send: VecDeque<(ItemId, Mark, bool, UserData)>,
    /// One of them is on its way.
    marking: bool,
    pictures: HashMap<PictureKey, Picture>,
    /// Counts up with every card put on screen.
    shown: u64,
    /// As of the last render: how many cards a row has, and how many times as big as their
    /// shape they are drawn to fill it.
    columns: usize,
    wider: f32,
    focus: FocusHandle,
}

impl Browse {
    pub(crate) fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        let (images, trouble) = match kept::pictures(cx) {
            Ok(cache) => {
                let server = connection.clone();
                let fetch: Fetch = Box::new(move |request| Box::pin(server.image(request)));
                let images = Images::new(connection.server_id.clone(), cache, fetch);
                (Some(Rc::new(images)), None)
            }
            Err(problem) => (None, Some(problem)),
        };
        let search_field = cx.new(|cx| TextField::new(cx).like(SEARCH_LIKE));
        // What is typed there is what is searched for, asked about once the typing pauses.
        cx.subscribe(&search_field, |this, field, _: &Changed, cx| {
            let typed = field.read(cx).text().to_owned();
            if let Some(term) = &mut this.level_mut().search {
                *term = typed;
                this.search_soon(cx);
                cx.notify();
            }
        })
        .detach();
        let mut this = Self {
            connection,
            images,
            trouble,
            levels: vec![Level::new("Home".to_owned(), None)],
            shelves: Vec::new(),
            home_loading: Task::ready(()),
            order: Order::Name,
            only: Only::Everything,
            narrowed: HashMap::new(),
            choice: None,
            keyboard: None,
            search_field,
            in_box: false,
            home_scroll: ScrollHandle::new(),
            sending_for_series: Task::ready(()),
            marks_to_send: VecDeque::new(),
            marking: false,
            pictures: HashMap::new(),
            shown: 0,
            columns: 1,
            wider: 1.,
            focus: cx.focus_handle(),
        };
        this.reload(cx);
        // How libraries were shown last time, read out of the way.
        cx.spawn(async move |this, cx| {
            let values = match kept::values() {
                Ok(values) => values,
                Err(problem) => {
                    return log::warn!("how libraries were shown could not be read: {problem}");
                }
            };
            let mut kept = [ORDER_KEY, SHOWN_KEY, NARROWED_KEY].map(|key| (key, String::new()));
            for (key, kept) in &mut kept {
                match values.get(key).await {
                    Ok(value) => *kept = value.unwrap_or_default(),
                    Err(problem) => {
                        log::warn!("what was kept ({key}) could not be read: {problem}")
                    }
                }
            }
            let [(_, order), (_, shown), (_, narrowed)] = kept;
            this.update(cx, |this, cx| {
                this.narrowed = narrowed_from(&narrowed);
                let order = Order::from_key(order.trim()).unwrap_or(this.order);
                let only = shown_from(shown.trim()).unwrap_or(this.only);
                if (order, only) != (this.order, this.only) {
                    (this.order, this.only) = (order, only);
                    if this.level().sortable {
                        this.reload(cx);
                    }
                }
            })
            .ok();
        })
        .detach();
        this
    }

    /// Shows the next choice of a library's items, from the top: everything, what is still to
    /// watch, the favourites. Keeps that for next time.
    fn change_shown(&mut self, cx: &mut Context<Self>) {
        let next = match self.only {
            Only::Everything => Only::Unplayed,
            Only::Unplayed => Only::Favorites,
            Only::Favorites => Only::Everything,
        };
        self.set_shown(next, cx);
    }

    fn set_shown(&mut self, only: Only, cx: &mut Context<Self>) {
        cx.notify();
        if !self.level().sortable || only == self.only {
            return;
        }
        self.only = only;
        let level = self.level_mut();
        (level.selected, level.moved) = (0, false);
        level.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.reload(cx);
        cx.notify();
        let shown = shown_label(self.only).to_owned();
        self.connection.keep(SHOWN_KEY, shown);
    }

    /// Shows libraries in the next order, from the top, and keeps that for next time.
    fn change_order(&mut self, cx: &mut Context<Self>) {
        self.set_order(self.order.next(), cx);
    }

    fn set_order(&mut self, order: Order, cx: &mut Context<Self>) {
        cx.notify();
        if !self.level().sortable || order == self.order {
            return;
        }
        self.order = order;
        let level = self.level_mut();
        (level.selected, level.moved) = (0, false);
        level.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.reload(cx);
        cx.notify();
        self.connection.keep(ORDER_KEY, self.order.key().to_owned());
    }

    /// Where the user is.
    /// Opens the list of what the library shown can be narrowed down by, and asks the server
    /// what that is.
    fn choose(&mut self, of: Pick, cx: &mut Context<Self>) {
        match of {
            Pick::Options => return self.choose_option(cx),
            Pick::SignOut => return self.list(of, vec!["Sign out".to_owned()], None, cx),
            Pick::MarkAll(on) => {
                let row = if on { "Mark watched" } else { "Mark unwatched" };
                return self.list(of, vec![row.to_owned()], None, cx);
            }
            _ => {}
        }
        let level = self.level();
        let (true, Some(parent)) = (level.sortable, level.parent.clone()) else {
            return;
        };
        let chosen = match of {
            // Each by what it is now: a row leads to the list of it.
            Pick::Filter => {
                let any = |by: Option<String>| by.unwrap_or_else(|| "any".to_owned());
                let rows = vec![
                    format!("Genre: {}", any(level.genre.clone())),
                    format!("Year: {}", any(level.year.map(|year| year.to_string()))),
                    format!("Show: {}", shown_label(self.only)),
                ];
                return self.list(of, rows, None, cx);
            }
            Pick::Genre => level.genre.clone(),
            Pick::Year => level.year.map(|year| year.to_string()),
            Pick::Letter => return self.choose_letter(cx),
            Pick::Shown => {
                let rows = [Only::Unplayed, Only::Favorites].map(shown_label);
                return self.list(
                    of,
                    rows.map(str::to_owned).into(),
                    Some(shown_label(self.only)),
                    cx,
                );
            }
            Pick::Order => {
                let rows = Order::ALL[1..].iter().map(|order| order.label().to_owned());
                return self.list(of, rows.collect(), Some(self.order.label()), cx);
            }
            Pick::Options | Pick::SignOut | Pick::MarkAll(_) => return,
        };
        let asking = self.connection.filters(parent);
        let loading = cx.spawn(async move |this, cx| {
            let answer = asking.await;
            this.update(cx, |this, cx| {
                let Some(choice) = &mut this.choice else {
                    return;
                };
                match answer {
                    Ok(filters) => {
                        let rows = match of {
                            Pick::Genre => filters.genres,
                            Pick::Year => filters.years.iter().map(i32::to_string).collect(),
                            // Not asked of the server.
                            _ => return,
                        };
                        choice.selected = row_of(&rows, chosen.as_deref());
                        choice.current = Some(choice.selected);
                        choice
                            .scroll
                            .scroll_to_item(choice.selected, ScrollStrategy::Center);
                        choice.rows = Some(rows);
                    }
                    Err(problem) => choice.problem = Some(problem),
                }
                cx.notify();
            })
            .ok();
        });
        self.choice = Some(Choice {
            of,
            rows: None,
            problem: None,
            selected: 0,
            current: None,
            parts: Vec::new(),
            options: Vec::new(),
            scroll: UniformListScrollHandle::default(),
            _loading: loading,
        });
        cx.notify();
    }

    /// Opens a list whose rows are known, on the row that says `chosen`, or on the first.
    fn list(&mut self, of: Pick, rows: Vec<String>, chosen: Option<&str>, cx: &mut Context<Self>) {
        let selected = row_of(&rows, chosen);
        self.choice = Some(Choice {
            of,
            selected,
            // A question has no row that is so now.
            current: matches!(of, Pick::Shown | Pick::Order).then_some(selected),
            parts: Vec::new(),
            options: Vec::new(),
            rows: Some(rows),
            problem: None,
            scroll: UniformListScrollHandle::default(),
            _loading: Task::ready(()),
        });
        cx.notify();
    }

    /// What there is to do here beside what the controller's buttons do, the search first.
    fn options(&self) -> Vec<Opt> {
        let level = self.level();
        let playable = |item: &MediaItem| item.playable.is_some();
        Opt::ALL
            .into_iter()
            .filter(|option| match option {
                Opt::Search | Opt::Size | Opt::Keys | Opt::Switch | Opt::SignOut => true,
                Opt::Letter => level.sortable && self.order == Order::Name,
                Opt::Filter | Opt::Order => level.sortable,
                Opt::FromStart => self.card_item(level.selected).is_some_and(playable),
                Opt::SkipUnasked => !self.connection.skips(),
                Opt::SkipAsked => self.connection.skips(),
            })
            .collect()
    }

    /// Opens the list of those.
    fn choose_option(&mut self, cx: &mut Context<Self>) {
        // Not while searching: every key there is for what is searched for.
        if self.level().search.is_some() {
            return;
        }
        let options = self.options();
        let rows = options.iter().skip(1).map(|option| match option {
            // Of what, which the list covers part of.
            Opt::FromStart => {
                let card = self.card_item(self.level().selected);
                let name = card.map_or("", |item| item.name.as_str());
                format!("{}: {name}", option.label())
            }
            // How each is now, as the line at the top says it, which a narrow window has
            // no room for.
            Opt::Filter => self.filter_label(),
            Opt::Order => self.sort_label(),
            _ => option.label().to_owned(),
        });
        self.choice = Some(Choice {
            of: Pick::Options,
            rows: Some(rows.collect()),
            problem: None,
            selected: 0,
            current: None,
            parts: (1..options.len())
                .filter(|&row| options[row].part() != options[row - 1].part())
                .collect(),
            options,
            scroll: UniformListScrollHandle::default(),
            _loading: Task::ready(()),
        });
        cx.notify();
    }

    /// What narrows the library the user is in, in the words the user reads: its genre,
    /// its year, and which of its items show. Empty where it shows all it has.
    fn narrowing(&self) -> Vec<String> {
        let level = self.level();
        let only = (self.only != Only::Everything).then(|| shown_label(self.only).to_owned());
        let year = level.year.map(|year| year.to_string());
        [level.genre.clone(), year, only]
            .into_iter()
            .flatten()
            .collect()
    }

    /// What the way to the list of that says: by what the library is narrowed down, so
    /// that one that shows less than it has says why.
    fn filter_label(&self) -> String {
        let narrowing = self.narrowing();
        if narrowing.is_empty() {
            "Filter".to_owned()
        } else {
            format!("Filter: {}", narrowing.join(", "))
        }
    }

    /// And the way to the orders: which one, where it is not the one libraries start in.
    fn sort_label(&self) -> String {
        if self.order == Order::Name {
            "Sort".to_owned()
        } else {
            format!("Sort: {}", self.order.label())
        }
    }

    /// Does `picked`, which the row of the list of more that was picked said; `row` is
    /// where that was.
    fn option(&mut self, picked: Option<Opt>, row: usize, cx: &mut Context<Self>) {
        cx.notify();
        // Whether intros are skipped changes under the eyes: the list stays, on that row,
        // and says how it is now.
        // So does the size: picked as a row it goes on to the next step, and round.
        if let Some(Opt::SkipUnasked | Opt::SkipAsked | Opt::Size) = picked {
            if picked == Some(Opt::Size) {
                size::pick_screen(size::after(size::picked(cx).screen()), cx);
            } else {
                self.connection.set_skips(picked == Some(Opt::SkipUnasked));
            }
            self.choose_option(cx);
            if let Some(choice) = &mut self.choice {
                choice.selected = row;
            }
            return;
        }
        match picked.unwrap_or(Opt::Search) {
            Opt::Search => self.search(cx),
            Opt::Letter => self.choose(Pick::Letter, cx),
            Opt::Filter => self.choose(Pick::Filter, cx),
            Opt::Order => self.choose(Pick::Order, cx),
            Opt::FromStart => self.open(self.level().selected, true, cx),
            // Done above.
            Opt::SkipUnasked | Opt::SkipAsked | Opt::Size => {}
            Opt::Keys => legend::toggle_keys(cx),
            Opt::Switch => cx.emit(Leave::Switch),
            Opt::SignOut => self.choose(Pick::SignOut, cx),
        }
    }

    /// What a controller's buttons and the keys do where the user is, for the line that
    /// says so: only what does something to the card the keys are on, and enter by what it
    /// does to that card.
    fn says(&self) -> (PadSays, KeysSay) {
        use pad::Button as B;
        let level = self.level();
        if let Some(choice) = &self.choice {
            if Some(choice.selected) == self.steps_row() {
                return (
                    vec![(B::Left, "smaller"), (B::Right, "bigger")],
                    vec![
                        ("left right", "smaller, bigger"),
                        ("enter", "next size"),
                        ("esc", "close"),
                    ],
                );
            }
            // To a controller nothing: that one button picks and one closes is known of
            // any (docs/decisions/0067).
            return (Vec::new(), vec![("enter", "pick"), ("esc", "close")]);
        }
        let card = self.card_item(level.selected);
        // Nothing to pick, and something went wrong: what there is to do is to ask again.
        if card.is_none() && level.problem.is_some() {
            return (
                vec![(B::Accept, "try again")],
                vec![("enter", "try again"), ("esc", "back")],
            );
        }
        let kind = card.map(|item| item.kind);
        // A library has no page, and is not watched by one press; nobody has either.
        let page = !matches!(kind, None | Some(ItemKind::Folder | ItemKind::Person));
        let favourite = !matches!(kind, None | Some(ItemKind::Person));
        let (searching, on_page) = (level.search.is_some(), level.about.is_some());
        let grid = !searching && !on_page;
        let about = if searching { "alt-enter" } else { "i" };
        // In the search's field no card is lit: the first press goes to what was found.
        let in_box = searching && self.in_box;
        // A controller's button, a key, what they do, and whether they do it here.
        let all = [
            (
                Some(B::Accept),
                Some("enter"),
                if in_box {
                    "to what was found"
                } else {
                    card.map_or("open", go_word)
                },
                // Only to something: out of the field, and where nothing has come yet.
                card.is_some(),
            ),
            (Some(B::West), None, "keys", searching),
            (Some(B::West), Some("w"), "watched", page && grid),
            (
                Some(B::North),
                Some(about),
                "about",
                page && !on_page && !in_box,
            ),
            (
                Some(B::LeftStick),
                Some("f"),
                "favourite",
                favourite && grid,
            ),
            (Some(B::Select), Some("/"), "search", grid),
            (Some(B::Start), Some("m"), "more", !searching),
            // The way back is a key's to say: a controller's is known.
            (None, Some("esc"), "back", !self.at_home()),
        ];
        let here = || all.iter().filter(|says| says.3);
        (
            here().filter_map(|says| Some((says.0?, says.2))).collect(),
            here().filter_map(|says| Some((says.1?, says.2))).collect(),
        )
    }

    /// Opens the list of letters to go to. Only while names give the order: a letter is no
    /// place in any other.
    fn choose_letter(&mut self, cx: &mut Context<Self>) {
        if self.order != Order::Name {
            return;
        }
        self.choice = Some(Choice {
            of: Pick::Letter,
            // All of them: one that no name begins with leads to the next that has one.
            rows: Some(('A'..='Z').map(String::from).collect()),
            problem: None,
            selected: 0,
            current: None,
            parts: Vec::new(),
            options: Vec::new(),
            scroll: UniformListScrollHandle::default(),
            _loading: Task::ready(()),
        });
        cx.notify();
    }

    /// Goes to where the names that begin with `letter` are, or would be; to the very first
    /// card for none. The server says how many of what is shown sort before the letter, and
    /// that is the place of the first that does not.
    // ponytail: a place past what has been fetched so far becomes the last card fetched.
    // Wait for its page once libraries are big enough to be still loading when asked.
    fn jump(&mut self, letter: Option<String>, cx: &mut Context<Self>) {
        cx.notify();
        let Some(letter) = letter else {
            return self.select(0, cx);
        };
        let level = self.level();
        let parent = level.parent.clone();
        let query = ItemQuery {
            name_before: Some(letter),
            // One, not none: 0 is no limit at all to the server.
            limit: Some(1),
            ..listing(parent.clone(), self.only, level.genre.clone(), level.year)
        };
        let asking = self.connection.items(query);
        cx.spawn(async move |this, cx| {
            let answer = asking.await;
            this.update(cx, |this, cx| {
                // Only if the user is still there.
                if this.level().parent != parent || !this.level().sortable {
                    return;
                }
                match answer {
                    Ok(before) => this.select(before.total, cx),
                    Err(problem) => this.level_mut().problem = Some(problem),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Goes to the first card or the last; in a list that is open, to its first row or last.
    fn go_to_end(&mut self, last: bool, cx: &mut Context<Self>) {
        let Some(choice) = &mut self.choice else {
            return self.select(if last { usize::MAX } else { 0 }, cx);
        };
        let rows = choice.rows.as_ref().map_or(0, Vec::len);
        choice.selected = if last { rows } else { 0 };
        choice
            .scroll
            .scroll_to_item(choice.selected, ScrollStrategy::Center);
        cx.notify();
    }

    /// Goes some rows up or down: about a windowful of cards, or of a list that is open.
    // ponytail: three rows of cards, whatever the window's height. Ask the list how many it
    // shows once somebody minds.
    fn page_along(&mut self, down: bool, cx: &mut Context<Self>) {
        let step = |from: usize, by: usize| {
            if down {
                from.saturating_add(by)
            } else {
                from.saturating_sub(by)
            }
        };
        if self.choice.is_none() {
            self.leave_field(cx);
        }
        let Some(choice) = &mut self.choice else {
            let target = step(self.level().selected, 3 * self.columns);
            return self.select(target, cx);
        };
        let last = choice.rows.as_ref().map_or(0, Vec::len);
        choice.selected = step(choice.selected, CHOICE_ROWS - 1).min(last);
        choice
            .scroll
            .scroll_to_item(choice.selected, ScrollStrategy::Center);
        cx.notify();
    }

    /// The row of the open list that is of steps to pick from, if it has one: the size.
    fn steps_row(&self) -> Option<usize> {
        let options = &self.choice.as_ref()?.options;
        options.iter().position(|option| *option == Opt::Size)
    }

    /// One step smaller or bigger, where the open list is on that row.
    fn choice_step(&mut self, up: bool, cx: &mut Context<Self>) {
        let on = self.choice.as_ref().map(|choice| choice.selected);
        if on.is_some() && on == self.steps_row() {
            size::pick_screen(size::beside(size::picked(cx).screen(), up), cx);
            cx.notify();
        }
    }

    /// Moves along the list that is open.
    fn choice_move(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(choice) = &mut self.choice else {
            return;
        };
        let last = choice.rows.as_ref().map_or(0, Vec::len);
        choice.selected = if down {
            (choice.selected + 1).min(last)
        } else {
            choice.selected.saturating_sub(1)
        };
        choice
            .scroll
            .scroll_to_item(choice.selected, ScrollStrategy::Center);
        cx.notify();
    }

    /// Takes the row the list is on. For a genre or a year the library is shown anew from the
    /// top, narrowed down by it, or by nothing of the kind for the first row; for a letter
    /// what is shown stays, and the selection goes there.
    fn choice_pick(&mut self, cx: &mut Context<Self>) {
        let Some(choice) = self.choice.take_if(|choice| choice.rows.is_some()) else {
            return;
        };
        let picked = picked(choice.rows.as_deref().unwrap_or_default(), choice.selected);
        if choice.of == Pick::Filter {
            match choice.selected {
                // Its first row: nothing narrows the library any more. Which items show
                // is the same for every library, and kept by itself.
                0 => {
                    if self.only != Only::Everything {
                        self.only = Only::Everything;
                        let shown = shown_label(self.only).to_owned();
                        self.connection.keep(SHOWN_KEY, shown);
                    }
                }
                1 => return self.choose(Pick::Genre, cx),
                2 => return self.choose(Pick::Year, cx),
                _ => return self.choose(Pick::Shown, cx),
            }
        }
        let level = self.level_mut();
        match choice.of {
            Pick::Filter => (level.genre, level.year) = (None, None),
            Pick::Genre => level.genre = picked,
            Pick::Year => level.year = picked.and_then(|year| year.parse().ok()),
            Pick::Letter => return self.jump(picked, cx),
            Pick::Options => {
                let picked = choice.options.get(choice.selected).copied();
                return self.option(picked, choice.selected, cx);
            }
            Pick::Shown => {
                let only = picked.as_deref().and_then(shown_from);
                return self.set_shown(only.unwrap_or(Only::Everything), cx);
            }
            Pick::Order => {
                let order = Order::ALL
                    .into_iter()
                    .find(|order| Some(order.label()) == picked.as_deref());
                return self.set_order(order.unwrap_or(Order::Name), cx);
            }
            Pick::SignOut => {
                if picked.is_some() {
                    cx.emit(Leave::SignOut);
                }
                return cx.notify();
            }
            Pick::MarkAll(_) => {
                if picked.is_some() {
                    self.mark(Mark::Watched, cx);
                }
                return cx.notify();
            }
        }
        (level.selected, level.moved) = (0, false);
        level.scroll.scroll_to_item(0, ScrollStrategy::Top);
        // Kept for the next time this library is opened, in this run or in another.
        let (library, narrowed) = (level.parent.clone(), (level.genre.clone(), level.year));
        if let Some(library) = library {
            if narrowed == (None, None) {
                self.narrowed.remove(&library);
            } else {
                self.narrowed.insert(library, narrowed);
            }
            let kept = narrowed_text(&self.narrowed);
            self.connection.keep(NARROWED_KEY, kept);
        }
        self.reload(cx);
        cx.notify();
    }

    /// The list that is open, if one is: under the far end of the line at the top.
    fn choice_list(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let choice = self.choice.as_ref()?;
        let words = |words: String, wrong: bool| {
            div()
                .p_2()
                .text_sm()
                .text_color(if wrong {
                    rgb(theme::WRONG)
                } else {
                    rgb(theme::TEXT_QUIET)
                })
                .child(words)
                .into_any_element()
        };
        // More rows than show: said, since nothing else tells that the list goes on.
        let rows = choice.names().map_or(0, |names| names.len());
        // No more of them than the window has room for under the line at the top, over the
        // line of keys: 52 and 44 high, and what the list is of is 36.
        let height = f32::from(window.viewport_size().height) / size::times(window);
        let room = (((height - 132.) / CHOICE_ROW).floor() as usize).clamp(3, CHOICE_ROWS);
        let goes_on = (rows > room).then(|| format!("{rows} in all"));
        let body = match (&choice.problem, choice.names()) {
            (Some(problem), _) => words(plainly(problem), true),
            (None, None) => words("asking the server".to_owned(), false),
            (None, Some(names)) => {
                let (count, shown) = (names.len(), names.len().min(room));
                let scroll = choice.scroll.0.borrow().base_handle.clone();
                let list = uniform_list(
                    "choice",
                    count,
                    cx.processor(move |this, rows: Range<usize>, _, cx| {
                        this.choice_rows(&names, rows, cx)
                    }),
                )
                .track_scroll(&choice.scroll)
                .h(sized(CHOICE_ROW * shown as f32));
                div()
                    .relative()
                    .child(list)
                    .child(app::scrollbar::bar("choice-bar", &scroll))
                    .into_any_element()
            }
        };
        Some(
            div()
                .absolute()
                .top(sized(52.))
                .right(sized(EDGE))
                .w(sized(260.))
                .p_1()
                .rounded_lg()
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::LINE))
                // A click here is for the list, not for the cards behind it.
                .occlude()
                .debug_selector(|| "choice".to_owned())
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .flex()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_QUIET))
                        .child(choice.of.title())
                        .children(goes_on.map(|goes_on| div().flex_none().child(goes_on))),
                )
                .child(body),
        )
    }

    fn choice_rows(
        &self,
        names: &[String],
        rows: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let choice = self.choice.as_ref();
        let selected = choice.map(|choice| choice.selected);
        let current = choice.and_then(|choice| choice.current);
        let parts = choice
            .map(|choice| choice.parts.clone())
            .unwrap_or_default();
        let steps_row = self.steps_row();
        let step = size::picked(cx).screen();
        rows.filter_map(|index| {
            let name = names.get(index)?.clone();
            // The steps themselves, each to click: the list stays as it is.
            let steps = (Some(index) == steps_row).then(|| {
                let pick = cx.listener(|_, step: &usize, _, cx| {
                    size::pick_screen(*step, cx);
                    cx.notify();
                });
                size::steps("size-steps", step, pick)
            });
            let row = div()
                .id(("choice-row", index))
                .h(sized(CHOICE_ROW))
                // The whole width, so that the row the list is on shows as one.
                .w_full()
                .px_2()
                .relative()
                .flex()
                .items_center()
                .gap_1()
                .rounded_md()
                .text_sm()
                .cursor_pointer()
                // The row the keys are on has a ring; the pointer's only the shade.
                .border_1()
                .border_color(if Some(index) == selected {
                    rgb(theme::ACCENT).into()
                } else {
                    gpui::transparent_black()
                })
                .when(Some(index) == selected, |row| row.bg(rgb(theme::RAISED)))
                .hover(|style| style.bg(rgb(theme::RAISED)))
                .active(|style| style.bg(rgb(theme::PRESSED)))
                // A tick by what is chosen now, where the list is of something chosen.
                .when(current.is_some(), |row| {
                    let tick = (Some(index) == current).then(|| {
                        Icon::Check
                            .element()
                            .size_4()
                            .text_color(rgb(theme::ACCENT))
                    });
                    row.child(div().flex_none().w(sized(18.)).children(tick))
                })
                .child(div().flex_1().min_w_0().truncate().child(name))
                .children(steps)
                // Another part of the list begins here. Not said beside the row the keys
                // are on, whose ring the line would lie on.
                .when(
                    parts.contains(&index)
                        && selected.is_none_or(|on| on != index && on + 1 != index),
                    |row| {
                        row.child(
                            div()
                                .absolute()
                                .top(px(-1.))
                                .left_2()
                                .right_2()
                                .h(px(1.))
                                .bg(rgb(theme::LINE)),
                        )
                    },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(choice) = &mut this.choice {
                        choice.selected = index;
                    }
                    this.choice_pick(cx);
                }));
            Some(row)
        })
        .collect()
    }

    /// Whether the board of keys to type with is on the screen.
    pub(crate) fn has_board(&self) -> bool {
        self.keyboard.is_some()
    }

    fn level(&self) -> &Level {
        // There is always home.
        &self.levels[self.levels.len() - 1]
    }

    fn level_mut(&mut self) -> &mut Level {
        let last = self.levels.len() - 1;
        &mut self.levels[last]
    }

    fn at_home(&self) -> bool {
        self.levels.len() == 1
    }

    /// The sections of where the user is, by name and by how many cards each has, in the
    /// order they are laid out. Below home there is one, without a name.
    fn sections(&self) -> Vec<(String, usize)> {
        let items = self.level().items.len();
        if self.level().about.is_some() {
            let cards = &self.level().items;
            let people = cards
                .iter()
                .filter(|item| item.kind == ItemKind::Person)
                .count();
            return [
                (String::new(), items.min(1)),
                ("Cast and crew".to_owned(), people),
                (
                    "More like this".to_owned(),
                    items.saturating_sub(1 + people),
                ),
            ]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .collect();
        }
        if !self.at_home() {
            return vec![(String::new(), items)];
        }
        self.shelves
            .iter()
            .map(|(name, shelf)| (name.clone(), shelf.len()))
            .chain([("Libraries".to_owned(), items)])
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    /// Which card is selected, in a way that survives cards coming and going before it: the
    /// name of its section and its item.
    fn selected_card(&self) -> Option<(String, ItemId)> {
        let selected = self.level().selected;
        let item = self.card_item(selected)?.id.clone();
        let mut end = 0;
        let section = self.sections().into_iter().find(|(_, count)| {
            end += count;
            selected < end
        })?;
        Some((section.0, item))
    }

    /// Makes a change to the cards and puts the selection back on the card it was on, if
    /// that is still there; otherwise on whatever is in its place.
    fn keeping_selection(&mut self, change: impl FnOnce(&mut Self)) {
        let was = self.selected_card().filter(|_| self.level().moved);
        change(self);
        if !self.level().moved {
            self.level_mut().selected = 0;
            return;
        }
        let found = was.and_then(|(section, item)| {
            cards_of(&self.sections(), &section)?
                .find(|index| self.card_item(*index).is_some_and(|card| card.id == item))
        });
        match found {
            Some(index) => self.level_mut().selected = index,
            None => self.keep_selection_in_range(),
        }
    }

    pub(crate) fn card_count(&self) -> usize {
        self.sections().iter().map(|(_, count)| count).sum()
    }

    /// The item of the card at `index`, counting all cards as they are laid out.
    fn card_item(&self, index: usize) -> Option<&MediaItem> {
        let items = &self.level().items;
        if self.at_home() {
            self.shelves
                .iter()
                .flat_map(|(_, shelf)| shelf)
                .chain(items)
                .nth(index)
        } else {
            items.get(index)
        }
    }

    /// Asks the server again for what is where the user is, page by page. What is shown stays
    /// until the first page of the new answer is there.
    // ponytail: every page is fetched, one after the other, whether anyone scrolls there or
    // not. Fetch by what is on screen once a library is big enough for that to matter.
    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        let connection = self.connection.clone();
        let depth = self.levels.len() - 1;
        let parent = self.level().parent.clone();
        let search = self.level().search.clone();
        let person = self.level().person.clone();
        let playlist = self.level().playlist;
        let (sort, descending) = if self.level().sortable {
            self.order.query()
        } else {
            (SortBy::Name, false)
        };
        let only = if self.level().sortable {
            self.only
        } else {
            Only::Everything
        };
        // Set for libraries only.
        let (genre, year) = (self.level().genre.clone(), self.level().year);
        if let Some(item) = self.level().about.clone() {
            let asking = connection.about(item);
            self.level_mut().loading = cx.spawn(async move |this, cx| {
                let answer = asking.await;
                this.update(cx, |this, cx| {
                    // The level this was asked for; it is dropped with its task otherwise.
                    let Some(level) = this.levels.get_mut(depth) else {
                        return;
                    };
                    match answer {
                        Ok((details, alike)) => {
                            level.items = page_cards(&details, alike);
                            level.total = Some(level.items.len());
                            level.problem = None;
                            level.details = Some(details);
                        }
                        Err(problem) => level.problem = Some(problem),
                    }
                    this.keep_selection_in_range();
                    cx.notify();
                })
                .ok();
            });
            return;
        }
        if search.as_ref().is_some_and(|term| term.trim().is_empty()) {
            // Nothing to search for yet.
            let level = self.level_mut();
            (level.items, level.total, level.selected) = (Vec::new(), None, 0);
            level.loading = Task::ready(());
            return cx.notify();
        }
        if self.at_home() {
            let asking = connection.home();
            self.home_loading = cx.spawn(async move |this, cx| {
                let answer = asking.await;
                this.update(cx, |this, cx| match answer {
                    Ok(shelves) => {
                        this.keeping_selection(|this| this.shelves = shelves);
                        cx.notify();
                    }
                    // Home still has its libraries.
                    Err(problem) => log::warn!("what to go on with could not be listed: {problem}"),
                })
                .ok();
            });
        }
        self.level_mut().loading = cx.spawn(async move |this, cx| {
            let mut start = 0;
            loop {
                let query = match (&search, &person) {
                    // What is called something like it, wherever it is.
                    (Some(term), _) => ItemQuery {
                        recursive: true,
                        kinds: vec![ItemKind::Movie, ItemKind::Series, ItemKind::Episode],
                        search: Some(term.trim().to_owned()),
                        ..ItemQuery::default()
                    },
                    // What somebody had a part in, wherever it is.
                    // ponytail: movies and series. An episode somebody was only a guest in is
                    // left out; ask for episodes too once a library has such guests.
                    (None, Some(person)) => ItemQuery {
                        recursive: true,
                        kinds: vec![ItemKind::Movie, ItemKind::Series],
                        person: Some(person.clone()),
                        ..ItemQuery::default()
                    },
                    (None, None) => listing(parent.clone(), only, genre.clone(), year),
                };
                let page = connection
                    .items(ItemQuery {
                        // A playlist comes as it was put together, which is how the server
                        // lists it when no order is asked for.
                        sort: (!playlist).then_some(sort),
                        descending,
                        start,
                        limit: Some(PAGE),
                        ..query
                    })
                    .await;
                let more = this.update(cx, |this, cx| {
                    // The level this was asked for; it is dropped with its task otherwise.
                    let level = this.levels.get_mut(depth)?;
                    cx.notify();
                    let more = match page {
                        Ok(page) => {
                            if start == 0 {
                                level.items.clear();
                                level.problem = None;
                            }
                            let got = page.items.len();
                            level.items.extend(page.items);
                            level.total = Some(page.total);
                            Some(got > 0 && level.items.len() < page.total)
                        }
                        Err(problem) => {
                            level.problem = Some(problem);
                            None
                        }
                    };
                    this.keep_selection_in_range();
                    more
                });
                // Also when the grid itself is gone.
                if !matches!(more, Ok(Some(true))) {
                    break;
                }
                start += PAGE;
            }
        });
    }

    fn keep_selection_in_range(&mut self) {
        let last = self.card_count().saturating_sub(1);
        let level = self.level_mut();
        level.selected = level.selected.min(last);
    }

    /// What to give the keyboard to for the grid to have it.
    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The names of the levels from home to here.
    fn path(&self) -> String {
        let names: Vec<&str> = self
            .levels
            .iter()
            .map(|level| level.name.as_str())
            .collect();
        names.join("  ›  ")
    }

    /// A scripted run's verdict on the grid: prints where the user is and what is there, and
    /// says whether there is something and nothing went wrong.
    pub(crate) fn check(&self) -> bool {
        let level = self.level();
        let pictures = self
            .pictures
            .values()
            .filter(|picture| picture.loaded.is_some())
            .count();
        let selected = self.card_item(level.selected).map(|item| {
            let marks = item.user_data;
            format!(
                "{} (watched={} favourite={})",
                item.name, marks.played, marks.favorite
            )
        });
        let problem = level.problem.as_deref().or(self.trouble.as_deref());
        let sections: Vec<String> = self
            .sections()
            .iter()
            .filter(|(name, _)| !name.is_empty())
            .map(|(name, count)| format!("{name}: {count}"))
            .collect();
        let board = if self.keyboard.is_some() {
            " keyboard=open"
        } else if self.in_box {
            // The keys are in the search's field, not on a card.
            " keys=field"
        } else {
            ""
        };
        let search = level
            .search
            .as_ref()
            .map_or_else(String::new, |term| format!(" search={term:?}{board}"));
        // A list that is open: its rows once it has them, and the one the keys are on.
        let list = self.choice.as_ref().map_or_else(String::new, |choice| {
            format!(" list={:?} row={}", choice.names(), choice.selected)
        });
        let order = if level.sortable {
            format!(
                " order={} shown={} genre={:?} year={:?}{list}",
                self.order.key(),
                shown_label(self.only),
                level.genre,
                level.year
            )
        } else {
            list
        };
        let page = level.details.as_ref().map_or_else(String::new, |details| {
            format!(
                " page={:?} credits={:?} buttons={:?}",
                facts(details),
                credits(&details.people),
                level.items.first().map_or_else(Vec::new, |item| {
                    let acts = page_acts(item);
                    acts.into_iter().map(|(_, says)| says).collect()
                })
            )
        });
        println!(
            "check: screen=browse at={:?}{search}{order}{page} items={} sections={sections:?} pictures={pictures} selected={selected:?} problem={problem:?} user={:?}",
            self.path(),
            level.items.len(),
            self.connection.who().1
        );
        self.card_count() > 0 && problem.is_none()
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let columns = self.columns;
        let last = self.card_count().saturating_sub(1);
        let selected = index.min(last);
        let level = self.level_mut();
        (level.selected, level.moved) = (selected, true);
        if self.at_home() {
            // Home is laid out as a name and a block of cards per section; bring the block
            // with the selected card into view.
            let mut end = 0;
            let section = self.sections().iter().position(|(_, count)| {
                end += count;
                selected < end
            });
            if let Some(section) = section {
                self.home_scroll.scroll_to_item(2 * section + 1);
            }
        } else if self.level().about.is_some() {
            // A page is its own card with the words, then a name and the cards like it.
            self.level()
                .page_scroll
                .scroll_to_item(if selected == 0 { 0 } else { 2 });
        } else {
            self.level()
                .scroll
                .scroll_to_item(selected / columns, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Moves the selection one card left or right, staying where it is at either end.
    fn sideways(&mut self, by: isize, cx: &mut Context<Self>) {
        // In an open list only a row of steps has a left and a right.
        if self.choice.is_some() {
            return self.choice_step(by > 0, cx);
        }
        let target = self.level().selected.saturating_add_signed(by);
        if target < self.card_count() {
            self.select(target, cx);
        }
    }

    /// Moves the selection a row up or down, staying where it is at the edge.
    fn updown(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.choice.is_some() {
            return self.choice_move(down, cx);
        }
        // Out of the search's field there is only down, to what was found.
        if self.leave_field(cx) {
            return;
        }
        let counts: Vec<usize> = self.sections().iter().map(|(_, count)| *count).collect();
        let rows = rows(&counts, self.columns);
        match vertical(&rows, self.level().selected, down) {
            Some(target) => self.select(target, cx),
            // Up from the first row of what was found is the field again.
            None if !down && self.level().search.is_some() => {
                self.in_box = true;
                cx.notify();
            }
            None => {}
        }
    }

    /// From the search's field to what was found, if the keys are in the field. Says
    /// whether they were: the press that brought them out does nothing else.
    fn leave_field(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.level().search.is_some() && self.in_box;
        // With nothing found there is nowhere to go.
        if was && self.card_count() > 0 {
            self.in_box = false;
            cx.notify();
        }
        was
    }

    /// Goes into what opens, plays what plays.
    ///
    /// What plays goes on from where the user left off in it, unless `from_start` says to
    /// begin it again.
    fn open(&mut self, index: usize, from_start: bool, cx: &mut Context<Self>) {
        let Some(item) = self.card_item(index).cloned() else {
            return;
        };
        // A list left open does not come along, nor the board of keys; and back from what
        // is opened, the keys are on its card.
        (self.choice, self.keyboard, self.in_box) = (None, None, false);
        let level = self.level_mut();
        (level.selected, level.moved) = (index, true);
        if item.kind == ItemKind::Person {
            let mut level = Level::new(item.name, None);
            level.person = Some(item.id);
            self.levels.push(level);
            self.reload(cx);
            cx.notify();
        } else if item.is_folder {
            let narrowed = self.narrowed.get(&item.id).cloned().unwrap_or_default();
            let mut level = Level::new(item.name, Some(item.id));
            level.sortable = item.kind == ItemKind::Folder;
            // A library comes back narrowed down as it was left.
            if level.sortable {
                (level.genre, level.year) = narrowed;
            }
            level.playlist = item.kind == ItemKind::Playlist;
            self.levels.push(level);
            self.reload(cx);
            cx.notify();
        } else if item.playable == Some(MediaKind::Video) {
            self.play_picked(item, from_start, cx);
        } else {
            log::warn!("{:?} neither opens nor plays as video", item.name);
        }
    }

    /// Shows a page about the card at `index`: what a card has no room for. A library has
    /// none, and neither has a page's own card beyond the page it is on.
    fn about(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.card_item(index).cloned() else {
            return;
        };
        // Nor has somebody: their card opens what they are in.
        if matches!(item.kind, ItemKind::Folder | ItemKind::Person)
            || self.level().about.as_ref() == Some(&item.id)
        {
            return;
        }
        // Back from the page, the keys are on its card.
        self.in_box = false;
        let level = self.level_mut();
        (level.selected, level.moved) = (index, true);
        let mut page = Level::new(item.name.clone(), None);
        page.about = Some(item.id.clone());
        // The card is there at once; the words come when the server has answered.
        page.items = vec![item];
        self.levels.push(page);
        self.reload(cx);
        cx.notify();
    }

    /// Plays what was picked. An episode brings its series along, so that the next one
    /// follows, into the next season too: the episodes are sent for first, wherever it was
    /// picked. Anything else plays alone.
    fn play_picked(&mut self, item: MediaItem, from_start: bool, cx: &mut Context<Self>) {
        let start_over = move |mut play: Play| {
            if from_start && let Some(picked) = play.items.get_mut(play.start) {
                picked.user_data.resume_position = Duration::ZERO;
            }
            play
        };
        // In a playlist what comes after it there follows, whatever it is.
        // ponytail: of what has been fetched of the playlist so far, a hundred at a time.
        if self.level().playlist {
            return cx.emit(start_over(play_among(&self.level().items, &item)));
        }
        let series = item
            .series
            .clone()
            .filter(|_| item.kind == ItemKind::Episode);
        let Some(series) = series else {
            return cx.emit(start_over(Play {
                items: vec![item],
                start: 0,
            }));
        };
        // ponytail: the whole series in one answer. Ask for what is around the episode only
        // (`startItemId` and `limit` of `/Shows/{id}/Episodes`) if one is ever too long for
        // that.
        let asking = self.connection.items(ItemQuery {
            parent: Some(series),
            recursive: true,
            kinds: vec![ItemKind::Episode],
            // Season after season: an episode's sort name starts with both its numbers.
            sort: Some(SortBy::Name),
            ..ItemQuery::default()
        });
        // A second pick while this one waits takes its place.
        self.sending_for_series = cx.spawn(async move |this, cx| {
            // Without its series the episode still plays.
            let episodes = asking.await.map_or_else(
                |problem| {
                    log::warn!("an episode's series could not be listed: {problem}");
                    Vec::new()
                },
                |page| page.items,
            );
            this.update(cx, |_, cx| {
                cx.emit(start_over(play_among(&episodes, &item)));
            })
            .ok();
        });
    }

    /// Every card's item where the user is, to change the ones that are the same item.
    fn card_items_mut(&mut self) -> impl Iterator<Item = &mut MediaItem> {
        let home = self.at_home();
        let last = self.levels.len() - 1;
        self.shelves
            .iter_mut()
            .flat_map(|(_, shelf)| shelf)
            .filter(move |_| home)
            .chain(self.levels[last].items.iter_mut())
    }

    fn set_marks(&mut self, item: &ItemId, data: UserData) {
        for card in self.card_items_mut().filter(|card| &card.id == item) {
            card.user_data = data;
        }
    }

    /// Turns a mark of the selected item on or off, after a question where that changes
    /// more than the one item.
    fn toggle(&mut self, mark: Mark, cx: &mut Context<Self>) {
        let Some(item) = self.card_item(self.level().selected) else {
            return;
        };
        let (holds_others, watched) = (item.is_folder, item.user_data.played);
        match (mark, item.kind) {
            // Nobody is watched, or a favourite. And a library is not watched by one press:
            // that would mark all there is in it.
            (_, ItemKind::Person) | (Mark::Watched, ItemKind::Folder) => {}
            // A series, a season, a collection: every item in it changes, and how each was
            // before is not known afterwards. Asked first.
            (Mark::Watched, _) if holds_others => self.choose(Pick::MarkAll(!watched), cx),
            _ => self.mark(mark, cx),
        }
    }

    /// Turns a mark of the selected item on or off. It shows at once; the server is told, and
    /// what it answers replaces the guess, or the old marks come back if it refuses.
    fn mark(&mut self, mark: Mark, cx: &mut Context<Self>) {
        let Some(item) = self.card_item(self.level().selected) else {
            return;
        };
        let (id, before) = (item.id.clone(), item.user_data);
        let on = match mark {
            Mark::Watched => !before.played,
            Mark::Favourite => !before.favorite,
        };
        self.set_marks(&id, marked(before, mark, on));
        cx.notify();
        self.marks_to_send.push_back((id, mark, on, before));
        if !self.marking {
            self.send_next_mark(cx);
        }
    }

    /// Sends the mark that has waited longest, and the next one when the server has answered.
    /// One at a time: given two changes to one item at the same moment, a 12.4.0 server keeps
    /// one and loses the other.
    fn send_next_mark(&mut self, cx: &mut Context<Self>) {
        let Some((id, mark, on, before)) = self.marks_to_send.pop_front() else {
            self.marking = false;
            return;
        };
        self.marking = true;
        let marking = self.connection.mark(id.clone(), mark, on);
        cx.spawn(async move |this, cx| {
            let answer = marking.await;
            this.update(cx, |this, cx| {
                // While more is on its way for this item, what shows is ahead of the server.
                let more_to_come = this.marks_to_send.iter().any(|(next, ..)| next == &id);
                match answer {
                    Ok(_) if more_to_come => {}
                    Ok(data) => this.set_marks(&id, data),
                    Err(problem) => {
                        // What was asked after this builds on a mark that did not happen.
                        this.marks_to_send.retain(|(next, ..)| next != &id);
                        this.set_marks(&id, before);
                        let said = format!("The mark was not kept. {}", plainly(&problem));
                        this.level_mut().problem = Some(said);
                    }
                }
                cx.notify();
                this.send_next_mark(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Starts a search: a level of its own, empty until something is typed.
    fn search(&mut self, cx: &mut Context<Self>) {
        let mut level = Level::new("Search".to_owned(), None);
        level.search = Some(String::new());
        self.levels.push(level);
        self.search_field
            .update(cx, |field, cx| field.set_text("", cx));
        // With the board of keys, for somebody who has been using a controller.
        self.keyboard = cx.try_global::<pad::InUse>().map(|_| Keyboard::default());
        self.in_box = true;
        self.reload(cx);
    }

    /// Types into what is searched for, where the caret is.
    fn search_type(&mut self, text: &str, cx: &mut Context<Self>) {
        self.search_field
            .update(cx, |field, cx| field.insert(text, cx));
    }

    /// Takes the character before the caret of what is searched for. Says whether there
    /// was one.
    fn search_erase(&mut self, cx: &mut Context<Self>) -> bool {
        self.search_field.update(cx, |field, cx| field.erase(cx))
    }

    /// A key that no binding took. While searching with the keys on what was found, or on
    /// the board of keys, it is typed into what is searched for, and the keys are the
    /// field's again; the field takes what is typed while it has them itself. Backspace
    /// with nothing left to take ends the search.
    fn search_key(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.platform || key.modifiers.control {
            return;
        }
        // In the list of letters, a letter's key is that letter picked. No other list takes
        // what is typed.
        if let Some(choice) = &mut self.choice {
            let rows = choice.rows.iter().flatten();
            let row = rows
                .into_iter()
                .position(|row| row.eq_ignore_ascii_case(&key.key));
            if let (Pick::Letter, Some(row)) = (choice.of, row) {
                choice.selected = row + 1;
                self.choice_pick(cx);
            }
            return;
        }
        if self.level().search.is_none() {
            return;
        }
        // The field has the keys: backspace comes on from it only with nothing to take.
        if self.search_field.read(cx).focus_handle().is_focused(window) {
            if key.key == "backspace" {
                self.back(cx);
            }
            return;
        }
        // The board on screen is asked first: the keys that are a controller's are its own.
        let typed = self.keyboard.as_mut().and_then(|board| board.key(&key.key));
        cx.notify();
        match typed {
            Some(Typed::Text(character)) => self.search_type(&character.to_string(), cx),
            Some(Typed::Erase) => {
                self.search_erase(cx);
            }
            // The board put away, the keys are on what was found with it, if anything was.
            Some(Typed::Done) => (self.keyboard, self.in_box) = (None, self.card_count() == 0),
            Some(_) => {}
            None if key.key == "backspace" => {
                self.in_box = true;
                if !self.search_erase(cx) {
                    self.back(cx);
                }
            }
            None => {
                if let Some(typed) = key.key_char.clone() {
                    self.in_box = true;
                    self.search_type(&typed, cx);
                }
            }
        }
    }

    /// Asks the server for what is searched for once the typing has paused.
    fn search_soon(&mut self, cx: &mut Context<Self>) {
        // Replacing the task drops the wait that was running.
        self.level_mut().loading = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_PAUSE).await;
            this.update(cx, |this, cx| this.reload(cx)).ok();
        });
    }

    /// A click on a key of the board.
    fn board_click(&mut self, row: usize, column: usize, cx: &mut Context<Self>) {
        let Some(board) = &mut self.keyboard else {
            return;
        };
        let typed = board.click(row, column);
        cx.notify();
        match typed {
            Typed::Text(character) => self.search_type(&character.to_string(), cx),
            Typed::Erase => {
                self.search_erase(cx);
            }
            Typed::Done => (self.keyboard, self.in_box) = (None, self.card_count() == 0),
            _ => {}
        }
    }

    /// Back up one level, unless this is home.
    fn back(&mut self, cx: &mut Context<Self>) {
        // A list that is open goes first.
        if self.choice.take().is_some() {
            return cx.notify();
        }
        if self.levels.len() > 1 {
            self.levels.pop();
            self.keyboard = None;
            // What was watched down there may show up here.
            self.reload(cx);
            cx.notify();
        }
    }

    /// Goes back to the level at `depth`, however many that is.
    fn back_to(&mut self, depth: usize, cx: &mut Context<Self>) {
        self.choice = None;
        if self.levels.len() > depth + 1 {
            self.levels.truncate(depth + 1);
            self.keyboard = None;
            self.reload(cx);
        }
        cx.notify();
    }

    /// Asks the server again for what would not load.
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.level_mut().problem = None;
        self.reload(cx);
        cx.notify();
    }

    /// Makes sure the picture for the card at `index` is there or on its way, and notes that
    /// it is on screen now. Returns which picture that is, if the item has one.
    fn want_picture(
        &mut self,
        index: usize,
        shape: Shape,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<PictureKey> {
        self.shown += 1;
        let (image, kind) = picture_of(self.card_item(index)?, shape)?;
        let image = image.clone();
        let key = (image.item.clone(), kind, image.tag.clone());
        if let Some(picture) = self.pictures.get_mut(&key) {
            picture.shown = self.shown;
            return Some(key);
        }
        let images = self.images.clone()?;
        // A blur needs few pixels: it is scaled up, which blurs it once more.
        let blur = image
            .blurhash
            .as_deref()
            .and_then(|hash| blurhash::bmp(hash, 16, 16))
            .map(|file| Arc::new(Image::from_bytes(ImageFormat::Bmp, file)));
        let dots = window.scale_factor() * size::times(window);
        // By quarters of how much wider the cards are drawn: a window dragged wider does
        // not ask for every width on the way.
        let wider = (self.wider * 4.).ceil() / 4.;
        let width = (shape.width * wider * dots).ceil() as u32;
        let request = ImageRequest::new(image.item, kind, image.tag, width);
        let fetched_key = key.clone();
        let fetching = cx.spawn(async move |this, cx| {
            let fetched = images.get(&request).await.and_then(|picture| {
                let format = format(&picture).ok_or("not a kind of picture this can show")?;
                Ok(Arc::new(Image::from_bytes(format, picture)))
            });
            this.update(cx, |this, cx| match fetched {
                Ok(loaded) => {
                    if let Some(picture) = this.pictures.get_mut(&fetched_key) {
                        picture.loaded = Some(loaded);
                        cx.notify();
                    }
                }
                Err(problem) => log::warn!("a picture could not be loaded: {problem}"),
            })
            .ok();
        });
        self.pictures.insert(
            key.clone(),
            Picture {
                blur,
                loaded: None,
                shown: self.shown,
                _fetching: fetching,
            },
        );
        Some(key)
    }

    /// Lets go of the pictures the grid has long moved on from, decoded copies included.
    fn forget_old_pictures(&mut self, window: &mut Window, cx: &mut App) {
        // Not at every card over the line: a quarter more may gather first.
        if self.pictures.len() <= KEPT_PICTURES + KEPT_PICTURES / 4 {
            return;
        }
        let shown = self
            .pictures
            .iter()
            .map(|(key, picture)| (key.clone(), picture.shown));
        for key in stale(shown.collect(), KEPT_PICTURES) {
            let Some(picture) = self.pictures.remove(&key) else {
                continue;
            };
            for image in [picture.blur, picture.loaded].into_iter().flatten() {
                // What GPUI drew from, and what it decoded to draw it.
                if let Some(decoded) = image.clone().get_render_image(window, cx) {
                    cx.drop_image(decoded, Some(window));
                }
                image.remove_asset(cx);
            }
        }
    }

    fn card(
        &mut self,
        index: usize,
        shape: Shape,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let picture = self
            .want_picture(index, shape, window, cx)
            .and_then(|key| self.pictures.get(&key));
        let blur = picture.and_then(|picture| picture.blur.clone());
        let loaded = picture.and_then(|picture| picture.loaded.clone());
        let item = self.card_item(index)?;
        let pictureless = picture.is_none();
        // While the keys are in the search's field, no card has them.
        let in_box = self.level().search.is_some() && self.in_box && self.keyboard.is_none();
        let selected = index == self.level().selected && !in_box;
        let (progress, played) = (progress(item), item.user_data.played);
        let favourite = item.user_data.favorite;
        // Away from its season, an episode says which series it is of.
        let level = self.level();
        let away =
            self.at_home() || level.search.is_some() || level.about.is_some() || level.playlist;
        let own = level.about.as_ref() == Some(&item.id);
        let name = if own {
            String::new()
        } else {
            label(item, away)
        };
        // What has a page gets a way to it for a pointer, which a click alone plays.
        let has_page = !own && !matches!(item.kind, ItemKind::Folder | ItemKind::Person);
        // A page's own card stands beside its words, as big as its shape says.
        let wider = if own { 1. } else { self.wider };
        let card = div()
            .id(("card", index))
            .debug_selector(|| format!("card-{index}"))
            .group("card")
            .flex_none()
            .w(sized(shape.width * wider))
            .flex()
            .flex_col()
            .gap(sized(6.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open(index, false, cx)))
            // The other button asks what it is.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.about(index, cx)),
            )
            .child(
                div()
                    .id(("picture", index))
                    .relative()
                    .w_full()
                    .h(sized(shape.height * wider))
                    .rounded_md()
                    .overflow_hidden()
                    .bg(rgb(theme::RAISED))
                    // Wide enough to find from across a room, and growing with the size.
                    .border(sized(3.))
                    .border_color(if selected {
                        rgb(theme::ACCENT)
                    } else {
                        rgb(theme::GROUND)
                    })
                    // The card under the pointer shows that it is, and that it is pressed.
                    .when(!selected, |picture| {
                        picture
                            .group_hover("card", |style| {
                                style.border_color(rgb(theme::LINE_STRONG))
                            })
                            .group_active("card", |style| style.border_color(rgb(theme::ACCENT)))
                    })
                    // The picture covers the blur once it is there.
                    .children(
                        blur.filter(|_| loaded.is_none()).map(|blur| {
                            img(blur).absolute().size_full().object_fit(ObjectFit::Fill)
                        }),
                    )
                    .children(loaded.map(|loaded| {
                        img(loaded)
                            .absolute()
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                    }))
                    // Nothing to show, and nothing on its way: the name, large and quiet.
                    .when(pictureless, |picture| {
                        picture.child(
                            div()
                                .size_full()
                                .p_3()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_center()
                                .text_color(rgb(theme::TEXT_QUIET))
                                .line_clamp(3)
                                .child(item.name.clone()),
                        )
                    })
                    // Seen to the end: a mark in the corner.
                    .when(played, |picture| {
                        picture.child(
                            div()
                                .absolute()
                                .top_1()
                                .right_1()
                                .p(sized(2.))
                                .rounded_full()
                                .bg(rgb(theme::ACCENT_FILL))
                                .child(
                                    Icon::Check.element().size_3().text_color(rgb(theme::WHITE)),
                                ),
                        )
                    })
                    // A favourite: a heart in the other corner.
                    .when(favourite, |picture| {
                        picture.child(
                            div()
                                .absolute()
                                .top_1()
                                .left_1()
                                .p(sized(2.))
                                .rounded_full()
                                .bg(rgba(theme::SHADE))
                                .child(
                                    Icon::Heart.element().size_3().text_color(rgb(theme::HEART)),
                                ),
                        )
                    })
                    // Left in the middle: how far, along the bottom.
                    .children(progress.map(|progress| {
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(sized(4.))
                            .bg(rgba(theme::SHADE))
                            // White, as the seek bar is: the accent would run into
                            // the ring of the card the keys are on.
                            .child(div().h_full().w(relative(progress)).bg(rgb(theme::WHITE)))
                    }))
                    // The way to its page: on the card the keys are on, and on the one
                    // under the pointer.
                    .when(has_page, |picture| {
                        picture.child(
                            div()
                                .id(("about", index))
                                .debug_selector(|| format!("about-{index}"))
                                .absolute()
                                .right_1()
                                .bottom_2()
                                .p_1()
                                .rounded_full()
                                .bg(rgba(theme::SHADE))
                                .when(!selected, |mark| {
                                    mark.invisible()
                                        .group_hover("card", |style| style.visible())
                                })
                                .hover(|style| style.bg(rgb(theme::ACCENT_FILL)))
                                .active(|style| style.bg(rgb(theme::ACCENT_FILL_OVER)))
                                // Not the dots of "More", which open a list.
                                .child(Icon::About.element().size_4().text_color(rgb(theme::WHITE)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    // Not for the card as well, which would play it.
                                    cx.stop_propagation();
                                    this.about(index, cx);
                                })),
                        )
                    }),
            )
            // A page says its own name beside the card, which keeps no room for one.
            .children((!own).then(|| {
                div()
                    .h(sized(NAME_HEIGHT))
                    .overflow_hidden()
                    .line_height(sized(NAME_LINE))
                    .line_clamp(2)
                    .text_sm()
                    .text_color(if selected {
                        rgb(theme::TEXT)
                    } else {
                        rgb(theme::TEXT_SOFT)
                    })
                    .child(name)
            }));
        Some(card)
    }

    /// Some rows of a folder's grid, which only builds the ones on screen.
    fn grid_rows(
        &mut self,
        rows: Range<usize>,
        shape: Shape,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let (columns, wider) = (self.columns, self.wider);
        let count = self.card_count();
        let rows = rows
            .map(|row| {
                let cards = (row * columns..count.min((row + 1) * columns))
                    .filter_map(|index| self.card(index, shape, window, cx));
                div()
                    .h(sized(shape.row_height(wider)))
                    .px(sized(EDGE))
                    .flex()
                    .gap(sized(GAP))
                    .children(cards.collect::<Vec<_>>())
            })
            .collect();
        self.forget_old_pictures(window, cx);
        rows
    }

    /// Home: its sections one under the other, each under its name. All of it is built; there
    /// is not much.
    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut page = div()
            .id("home")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.home_scroll)
            .flex()
            .flex_col();
        let mut first = 0;
        for (name, count) in self.sections() {
            let cards: Vec<_> = (first..first + count)
                .filter_map(|index| self.card(index, WIDE, window, cx))
                .collect();
            first += count;
            page = page
                .child(
                    // A heading, not a caption: no smaller and no quieter than the
                    // names under the cards.
                    div()
                        .px(sized(EDGE))
                        .pb_2()
                        .text_color(rgb(theme::TEXT_SOFT))
                        .child(name),
                )
                .child(
                    div()
                        .px(sized(EDGE))
                        .pb(sized(GAP))
                        .flex()
                        .flex_wrap()
                        .gap(sized(GAP))
                        .children(cards),
                );
        }
        self.forget_old_pictures(window, cx);
        page
    }

    /// A page about one item: the item as a card with what is known about it next to it, and
    /// under that what the server finds to be like it.
    fn page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let shape = Shape::of(&self.level().items);
        let own = self.card(0, shape, window, cx);
        // After the page's own card, each section's cards under its name.
        let mut shelves = Vec::new();
        let mut start = 0;
        for (name, count) in self.sections() {
            let cards = start..start + count;
            start = cards.end;
            if !name.is_empty() {
                let cards: Vec<_> = cards
                    .filter_map(|index| self.card(index, shape, window, cx))
                    .collect();
                shelves.push((name, cards));
            }
        }
        let level = self.level();
        let quiet = rgb(theme::TEXT_QUIET);
        let mut words = div().flex_1().min_w_0().flex().flex_col().gap_3();
        if let Some(item) = level.items.first() {
            words = words.child(div().text_2xl().child(label(item, true)));
        }
        if let Some(details) = &level.details {
            words = words
                .child(div().text_sm().text_color(quiet).child(facts(details)))
                .children(
                    details
                        .tagline
                        .clone()
                        .map(|line| div().italic().child(line)),
                )
                .children(details.item.overview.clone().map(|plot| div().child(plot)))
                .children(
                    credits(&details.people)
                        .into_iter()
                        .map(|line| div().text_sm().text_color(quiet).child(line)),
                );
        }
        if let Some(item) = level.items.first() {
            words = words.child(self.page_buttons(item, cx));
        }
        let mut page = div()
            .id("page")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&level.page_scroll)
            .flex()
            .flex_col()
            .child(
                div()
                    .px(sized(EDGE))
                    .pb(sized(GAP))
                    .flex()
                    .gap(sized(GAP))
                    .children(own)
                    .child(words),
            );
        for (name, cards) in shelves {
            page = page
                .child(
                    div()
                        .px(sized(EDGE))
                        .pb_2()
                        .text_color(rgb(theme::TEXT_SOFT))
                        .child(name),
                )
                .child(
                    div()
                        .px(sized(EDGE))
                        .pb(sized(GAP))
                        .flex()
                        .flex_wrap()
                        .gap(sized(GAP))
                        .children(cards),
                );
        }
        self.forget_old_pictures(window, cx);
        page
    }

    /// The buttons of a page about `item`: what the keys do with the page's own card, to
    /// click. Each names its key, or a controller's button, while the selection is on that
    /// card and the key would do the same.
    fn page_buttons(&self, item: &MediaItem, cx: &mut Context<Self>) -> Div {
        let on_own = self.level().selected == 0;
        let kind = cx.try_global::<pad::InUse>().map(|in_use| in_use.0);
        let acts = page_acts(item);
        let plays = acts.first().is_some_and(|(act, _)| *act == Act::Go);
        let buttons = acts.into_iter().map(|(act, says)| {
            // A key is not written on what it does: only a controller's button is,
            // while one is in use.
            let (_, button) = act.press();
            let press = kind.and_then(|kind| button.map(|button| kind.label(button)));
            let lit = match act {
                Act::Watched => item.user_data.played,
                Act::Favourite => item.user_data.favorite,
                Act::Go | Act::FromStart => false,
            };
            let icon = match act {
                Act::Go if !item.is_folder => Some((Icon::Play, theme::WHITE)),
                Act::Watched if lit => Some((Icon::Check, theme::ACCENT)),
                Act::Favourite if lit => Some((Icon::Heart, theme::HEART)),
                _ => None,
            };
            let name = match act {
                Act::Go => "act-go",
                Act::FromStart => "act-from-start",
                Act::Watched => "act-watched",
                Act::Favourite => "act-favourite",
            };
            let button = div()
                .id(name)
                .debug_selector(|| name.to_owned())
                .h(sized(36.))
                .px_3()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .rounded_md()
                .border_1()
                .text_sm()
                .cursor_pointer()
                .children(
                    icon.map(|(icon, colour)| icon.element().size_4().text_color(rgb(colour))),
                )
                .child(says)
                .children(press.filter(|_| on_own).map(|press| {
                    if act == Act::Go {
                        legend::cap_on_fill(press)
                    } else {
                        legend::cap(press)
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| match act {
                    Act::Go => this.open(0, false, cx),
                    Act::FromStart => this.open(0, true, cx),
                    Act::Watched | Act::Favourite => {
                        // The page's own item, wherever the selection is.
                        this.level_mut().selected = 0;
                        let mark = if act == Act::Watched {
                            Mark::Watched
                        } else {
                            Mark::Favourite
                        };
                        this.toggle(mark, cx);
                    }
                }));
            // One of them leads: the one enter is for.
            if act == Act::Go {
                button
                    .bg(rgb(theme::ACCENT_FILL))
                    .border_color(rgb(theme::ACCENT_FILL))
                    .text_color(rgb(theme::WHITE))
                    .hover(|style| style.bg(rgb(theme::ACCENT_FILL_OVER)))
                    .active(|style| style.bg(rgb(theme::ACCENT_DIM)))
            } else {
                button
                    .bg(rgb(theme::SURFACE))
                    .border_color(rgb(if lit {
                        theme::ACCENT
                    } else {
                        theme::LINE_STRONG
                    }))
                    .hover(|style| style.bg(rgb(theme::RAISED)))
                    .active(|style| style.bg(rgb(theme::PRESSED)))
            }
        });
        div()
            .pt_1()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(buttons)
            .when(!plays, |row| {
                row.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_QUIET))
                        .child("This does not play here."),
                )
            })
    }

    /// What is said about where the user is: a problem (`true`), or how much there is.
    fn status(&self) -> (String, bool) {
        let level = self.level();
        if let Some(problem) = level.problem.as_ref().or(self.trouble.as_ref()) {
            return (plainly(problem), true);
        }
        let status = match level.total {
            None if level.search.as_ref().is_some_and(String::is_empty) => {
                "type what to look for".to_owned()
            }
            None => "asking the server".to_owned(),
            Some(0) if level.search.is_some() => "nothing is called that".to_owned(),
            // Home says what it has section by section, a page in its own words.
            Some(_) if self.at_home() || level.about.is_some() => String::new(),
            Some(0) => "nothing here".to_owned(),
            Some(total) if level.items.len() < total => {
                format!("{} of {total}", level.items.len())
            }
            Some(1) => "1 item".to_owned(),
            Some(total) => format!("{total} items"),
        };
        (status, false)
    }

    /// The line at the top: the way back if there is one, where the user is, and the status.
    fn heading(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let wide = width >= NARROW;
        let back = (!self.at_home()).then(|| {
            div()
                .id("back")
                .debug_selector(|| "back".to_owned())
                .p_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::RAISED)))
                .active(|style| style.bg(rgb(theme::PRESSED)))
                .child(Icon::Back.element().size_5().text_color(rgb(theme::TEXT)))
                .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
        });
        // At home, at the far end of the line: who is signed in. The ways out are in the
        // list of what else there is, where a stray click does not find them.
        let who = self.at_home().then(|| {
            div()
                .px_2()
                .text_sm()
                // Quieter than what can be clicked beside it: it only says who.
                .text_color(rgb(theme::TEXT_QUIET))
                .debug_selector(|| "signed-in".to_owned())
                .child(self.connection.who().1)
        });
        // What the keys reach that a pointer has to find: the search, and what else there is.
        let tool = |id: &'static str, icon: Icon, label: &'static str| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .h(sized(32.))
                .px_2()
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .rounded_md()
                .text_sm()
                .text_color(rgb(theme::TEXT_SOFT))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::RAISED)))
                .active(|style| style.bg(rgb(theme::PRESSED)))
                .child(icon.element().size_4().text_color(rgb(theme::TEXT_SOFT)))
                .child(label)
        };
        let searching = self.level().search.is_some();
        let search = (!searching).then(|| {
            tool("search", Icon::Search, "Search")
                .on_click(cx.listener(|this, _, _, cx| this.search(cx)))
        });
        // What a list that is open is of: what opened it is lit.
        let open = self.choice.as_ref().map(|choice| choice.of);
        let more = (!searching).then(|| {
            tool("more", Icon::More, "More")
                .when(open == Some(Pick::Options), |tool| {
                    tool.bg(rgb(theme::RAISED))
                })
                .on_click(cx.listener(|this, _, _, cx| this.choose(Pick::Options, cx)))
        });
        // In a library, before those: what it is narrowed down by, and its order. Two
        // things to press, as the libraries people know have them (docs/decisions/0067),
        // each saying how it is where that is not how libraries start. Not in a narrow
        // window: they are in the list of what else there is.
        let level = self.level();
        let choices = level.sortable && wide;
        let plain = |id: &'static str, label: String, of: &'static [Pick], lit: bool| {
            let is_open = open.is_some_and(|open| of.contains(&open));
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .h(sized(32.))
                .px_2()
                .flex()
                .flex_none()
                .items_center()
                .rounded_md()
                .text_sm()
                // The one that leaves some of the library out stands out.
                .text_color(rgb(if lit { theme::ACCENT } else { theme::TEXT_SOFT }))
                .when(is_open, |tool| tool.bg(rgb(theme::RAISED)))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::RAISED)))
                .active(|style| style.bg(rgb(theme::PRESSED)))
                .max_w(sized(280.))
                .child(div().min_w_0().truncate().child(label))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(of[0], cx)))
        };
        let narrowed = !self.narrowing().is_empty();
        let filter = choices.then(|| {
            const OF: &[Pick] = &[Pick::Filter, Pick::Genre, Pick::Year, Pick::Shown];
            plain("filter", self.filter_label(), OF, narrowed)
        });
        let order = choices.then(|| plain("order", self.sort_label(), &[Pick::Order], false));
        let only_some = self.only != Only::Everything;
        let by_year = level.year.map(|year| year.to_string());
        let (mut status, wrong) = self.status();
        // What went wrong has a line of its own, under this one; and that there is nothing
        // is said where the cards would be.
        if wrong || self.nothing_yet().is_some() {
            status.clear();
        }
        // Without room for the choices, the status says what they leave of the library.
        if level.sortable && !wide && !wrong {
            let only = only_some.then(|| shown_label(self.only).to_owned());
            for part in [level.genre.clone(), by_year, only].into_iter().flatten() {
                status = format!("{status}  ·  {part}");
            }
        }
        // Where the user is, each level a way back to it.
        let last = self.levels.len() - 1;
        let crumbs = self.levels.iter().enumerate().flat_map(|(depth, level)| {
            let crumb = div()
                .id(("crumb", depth))
                .flex_none()
                .child(level.name.clone());
            let crumb = if depth == last {
                crumb
            } else {
                crumb
                    .text_color(rgb(theme::TEXT_SOFT))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT)))
                    .on_click(cx.listener(move |this, _, _, cx| this.back_to(depth, cx)))
            };
            let then = (depth < last).then(|| {
                div()
                    .flex_none()
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child("›")
                    .into_any_element()
            });
            std::iter::once(crumb.into_any_element()).chain(then)
        });
        let crumbs: Vec<AnyElement> = crumbs.collect();
        div()
            .flex_none()
            .h(sized(52.))
            .px(sized(EDGE))
            .flex()
            .items_center()
            .gap_3()
            .children(back)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .debug_selector(|| "path".to_owned())
                    .children(crumbs),
            )
            // What is searched for, as it is typed. Lit while the keys are its own, or the
            // board's that types into it.
            .children(self.level().search.is_some().then(|| {
                let typing = self.in_box || self.keyboard.is_some();
                div()
                    .id("search-field")
                    .debug_selector(|| "search-field".to_owned())
                    .h(sized(32.))
                    .w(sized(260.))
                    .flex()
                    .items_center()
                    .rounded_md()
                    .overflow_hidden()
                    .bg(rgb(theme::SURFACE))
                    .border_1()
                    .border_color(rgb(if typing {
                        theme::ACCENT
                    } else {
                        theme::LINE_STRONG
                    }))
                    // As the button goes down, which is when the field itself takes the keys.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.in_box = true;
                            cx.notify();
                        }),
                    )
                    .child(self.search_field.clone())
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(status),
            )
            .children(filter)
            .children(order)
            .children(search)
            .children(more)
            .children(who)
    }
}

impl Browse {
    /// What stands where the cards would be while there are none: something that turns
    /// while the server is asked, and the words for nothing having come of it.
    fn nothing_yet(&self) -> Option<Div> {
        let level = self.level();
        if self.card_count() > 0 || level.about.is_some() {
            return None;
        }
        // What went wrong has a line of its own at the top.
        let (status, wrong) = self.status();
        let typed = !level.search.as_ref().is_some_and(String::is_empty);
        let asking = level.total.is_none() && !wrong && typed;
        Some(
            div()
                .debug_selector(|| "nothing-yet".to_owned())
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .text_color(rgb(theme::TEXT_QUIET))
                .children(asking.then(|| app::turning(32.)))
                .children((!wrong).then_some(status))
                // And what to try, where a search found nothing.
                .children((level.search.is_some() && level.total == Some(0)).then(|| {
                    div()
                        .text_sm()
                        .child("A search looks for part of a name: try fewer letters.")
                })),
        )
    }

    /// What went wrong, in a line of its own under the top one, whole; and beside it a way
    /// to ask again where the level would not load.
    fn trouble_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (problem, true) = self.status() else {
            return None;
        };
        let again = self.level().problem.is_some().then(|| {
            // Enter asks again too where there is nothing else for it to do.
            let press = (self.card_count() == 0)
                .then(|| legend::press(pad::Button::Accept, cx))
                .flatten();
            div()
                .id("again")
                .debug_selector(|| "again".to_owned())
                .h(sized(32.))
                .px_2()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(theme::LINE_STRONG))
                .text_sm()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::RAISED)))
                .active(|style| style.bg(rgb(theme::PRESSED)))
                .child(Icon::Again.element().size_4().text_color(rgb(theme::TEXT)))
                .child("Try again")
                .children(press)
                .on_click(cx.listener(|this, _, _, cx| this.retry(cx)))
        });
        Some(
            div()
                .flex_none()
                .px(sized(EDGE))
                .pb_3()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(rgb(theme::WRONG))
                        .debug_selector(|| "problem".to_owned())
                        .child(problem),
                )
                .children(again),
        )
    }
}

impl Render for Browse {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let depth = self.levels.len() - 1;
        let searching = self.level().search.is_some();
        // The field has the text of the search that is looked at, which may be one come
        // back to.
        if let Some(term) = &self.level().search
            && self.search_field.read(cx).text() != term
        {
            let term = term.clone();
            self.search_field
                .update(cx, |field, cx| field.set_text(&term, cx));
        }
        // The keys are the field's own, or the grid's: whichever, while they are here at all.
        let typing = searching && self.keyboard.is_some();
        let in_box = searching && self.in_box && !typing && self.choice.is_none();
        let wanted = if in_box {
            self.search_field.read(cx).focus_handle()
        } else {
            self.focus.clone()
        };
        if self.focus.contains_focused(window, cx) && !wanted.is_focused(window) {
            window.focus(&wanted, cx);
        }
        // Where the next character goes shows while the board types too.
        self.search_field
            .update(cx, |field, cx| field.hold_caret(typing, cx));
        let shape = if self.at_home() {
            WIDE
        } else if searching {
            // What is found is of all kinds; posters are what most of it has.
            POSTER
        } else {
            Shape::of(&self.level().items)
        };
        // In the lengths this is written in, which the window may draw bigger.
        let width = f32::from(window.viewport_size().width) / size::times(window);
        self.columns = shape.columns(width);
        self.wider = shape.wider(width, self.columns);
        // Each with the bar that says how far it goes (`app::scrollbar`).
        let cards: AnyElement = if let Some(nothing) = self.nothing_yet() {
            nothing.into_any_element()
        } else if self.at_home() {
            let home = self.home(window, cx);
            app::scrollbar::beside(home, "home-bar", &self.home_scroll).into_any_element()
        } else if self.level().about.is_some() {
            let page = self.page(window, cx);
            let scroll = self.level().page_scroll.clone();
            app::scrollbar::beside(page, ("page-bar", depth), &scroll).into_any_element()
        } else {
            let rows = self.card_count().div_ceil(self.columns);
            // A list of its own per level: rows differ in height between levels, and each
            // level keeps its own place.
            let list = uniform_list(
                ("grid", depth),
                rows,
                cx.processor(move |this, rows: Range<usize>, window, cx| {
                    this.grid_rows(rows, shape, window, cx)
                }),
            )
            .track_scroll(&self.level().scroll)
            .flex_1();
            let scroll = self.level().scroll.0.borrow().base_handle.clone();
            app::scrollbar::beside(list, ("grid-bar", depth), &scroll).into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::TEXT))
            .track_focus(&self.focus)
            .relative()
            .key_context(if searching && self.keyboard.is_some() {
                TYPING
            } else if self.choice.is_some() {
                CHOOSING
            } else if searching {
                SEARCHING
            } else {
                CONTEXT
            })
            .on_action(cx.listener(|_, _: &legend::ShowKeys, _, cx| {
                legend::toggle_keys(cx);
            }))
            .on_action(cx.listener(|this, _: &ChooseGenre, _, cx| {
                this.choose(Pick::Genre, cx);
            }))
            .on_action(cx.listener(|this, _: &ChooseYear, _, cx| {
                this.choose(Pick::Year, cx);
            }))
            .on_action(cx.listener(|this, _: &ChooseLetter, _, cx| {
                this.choose(Pick::Letter, cx);
            }))
            .on_action(cx.listener(|this, _: &First, _, cx| this.go_to_end(false, cx)))
            .on_action(cx.listener(|this, _: &Last, _, cx| this.go_to_end(true, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.page_along(false, cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.page_along(true, cx)))
            .on_action(cx.listener(|this, _: &Options, _, cx| {
                this.choose(Pick::Options, cx);
            }))
            .on_action(cx.listener(|this, _: &Keys, _, cx| {
                this.keyboard = Some(Keyboard::default());
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Search, _, cx| this.search(cx)))
            .on_action(cx.listener(|this, _: &ChangeOrder, _, cx| this.change_order(cx)))
            .on_action(cx.listener(|this, _: &ChangeShown, _, cx| this.change_shown(cx)))
            .on_action(cx.listener(|this, _: &About, _, cx| {
                if !this.leave_field(cx) {
                    this.about(this.level().selected, cx);
                }
            }))
            .on_key_down(cx.listener(|this, event, window, cx| {
                this.search_key(event, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.sideways(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.sideways(1, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.updown(false, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.updown(true, cx)))
            .on_action(cx.listener(|this, _: &Open, _, cx| {
                if this.choice.is_some() {
                    return this.choice_pick(cx);
                }
                // Nothing to open, and something went wrong: asked again.
                if this.card_count() == 0 && this.level().problem.is_some() {
                    return this.retry(cx);
                }
                // Out of the search's field first: no card was lit to open.
                if !this.leave_field(cx) {
                    this.open(this.level().selected, false, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenFromStart, _, cx| {
                if !this.leave_field(cx) {
                    this.open(this.level().selected, true, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
            // A pointer's button for going back is the key for it.
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, _, cx| this.back(cx)),
            )
            .on_action(cx.listener(|this, _: &SignOut, _, cx| {
                this.choose(Pick::SignOut, cx);
            }))
            .on_action(cx.listener(|_, _: &SwitchUser, _, cx| cx.emit(Leave::Switch)))
            .on_action(cx.listener(|this, _: &ToggleWatched, _, cx| {
                this.toggle(Mark::Watched, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleFavourite, _, cx| {
                this.toggle(Mark::Favourite, cx);
            }))
            .child(self.heading(width, cx))
            .children(self.trouble_line(cx))
            .child(cards)
            // What to press here: a controller's buttons while one is in use, or the keys
            // when they are asked for. The board of keys has a line of its own.
            .children(
                self.keyboard
                    .is_none()
                    .then(|| {
                        let (buttons, keys) = self.says();
                        legend::line(&buttons, &keys, cx)
                    })
                    .flatten()
                    .map(|line| {
                        div()
                            .flex_none()
                            .h(sized(32.))
                            .px(sized(EDGE))
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .child(line)
                    }),
            )
            .children(self.keyboard.filter(|_| searching).map(|keyboard| {
                let in_use = cx.try_global::<pad::InUse>();
                keyboard.render(
                    in_use.map_or(pad::Kind::default(), |in_use| in_use.0),
                    false,
                    |row, column| {
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.board_click(row, column, cx);
                        }))
                    },
                )
            }))
            // A click beside a list that is open closes it, and is for nothing under it.
            .children(self.choice.is_some().then(|| {
                div()
                    .id("beside-choice")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice = None;
                        cx.notify();
                    }))
            }))
            .children(self.choice_list(window, cx))
    }
}

/// Which cards the section called `name` has, counting all cards of `sections` as they are
/// laid out one after another.
fn cards_of(sections: &[(String, usize)], name: &str) -> Option<std::ops::Range<usize>> {
    let mut first = 0;
    for (section, count) in sections {
        if section == name {
            return Some(first..first + count);
        }
        first += count;
    }
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use domain::UserData;
    use std::time::Duration;

    pub(crate) fn item(kind: ItemKind, name: &str) -> MediaItem {
        MediaItem {
            id: ItemId::from(name),
            name: name.to_owned(),
            kind,
            is_folder: false,
            playable: None,
            production_year: None,
            runtime: None,
            overview: None,
            series_name: None,
            index_number: None,
            parent_index_number: None,
            series: None,
            user_data: UserData::default(),
            primary_image: None,
            backdrop_image: None,
        }
    }

    fn image(tag: &str) -> ItemImage {
        ItemImage {
            item: ItemId::from("owner"),
            tag: tag.to_owned(),
            blurhash: None,
        }
    }

    #[test]
    fn as_many_cards_as_fit_and_never_none() {
        // 960 wide: 24 at either edge leaves 912, which five posters of 150 and four gaps of
        // 16 fit into (814) and six do not (980); of the wide ones, three (752) and not four.
        assert_eq!(POSTER.columns(960.), 5);
        assert_eq!(WIDE.columns(960.), 3);
        assert_eq!(POSTER.columns(24. + 150. + 24.), 1);
        assert_eq!(POSTER.columns(24. + 150. + 16. + 150. + 24.), 2);
        assert_eq!(POSTER.columns(24. + 150. + 16. + 149. + 24.), 1);
        assert_eq!(POSTER.columns(10.), 1);
        assert_eq!(WIDE.columns(0.), 1);
        // Drawn as much wider as fills the row: its end is as far from the right edge as
        // its beginning from the left. Never smaller than the shape.
        for (shape, width) in [(POSTER, 960.), (WIDE, 960.), (POSTER, 1280.), (WIDE, 700.)] {
            let columns = shape.columns(width);
            let wider = shape.wider(width, columns);
            let row = columns as f32 * shape.width * wider + (columns - 1) as f32 * GAP;
            assert!(
                (row + 2. * EDGE - width).abs() < 0.01,
                "{shape:?} in {width}"
            );
            assert!((1. ..2.).contains(&wider));
        }
        assert_eq!(POSTER.wider(10., 1), 1.);
    }

    #[test]
    fn episodes_get_wide_cards() {
        assert_eq!(Shape::of(&[item(ItemKind::Movie, "a")]), POSTER);
        assert_eq!(Shape::of(&[item(ItemKind::Episode, "a")]), WIDE);
        assert_eq!(Shape::of(&[item(ItemKind::Season, "a")]), POSTER);
        assert_eq!(Shape::of(&[]), POSTER);
    }

    #[test]
    fn a_wide_card_takes_a_backdrop_and_an_episode_its_still() {
        let mut movie = item(ItemKind::Movie, "a");
        assert_eq!(picture_of(&movie, WIDE), None);
        movie.primary_image = Some(image("poster"));
        let tag_and_kind = |item: &MediaItem, shape| {
            picture_of(item, shape).map(|(image, kind)| (image.tag.clone(), kind))
        };
        // No backdrop: the poster has to do.
        assert_eq!(
            tag_and_kind(&movie, WIDE),
            Some(("poster".to_owned(), ImageKind::Primary))
        );
        movie.backdrop_image = Some(image("backdrop"));
        assert_eq!(
            tag_and_kind(&movie, WIDE),
            Some(("backdrop".to_owned(), ImageKind::Backdrop))
        );
        assert_eq!(
            tag_and_kind(&movie, POSTER),
            Some(("poster".to_owned(), ImageKind::Primary))
        );

        let mut episode = item(ItemKind::Episode, "a");
        episode.primary_image = Some(image("still"));
        episode.backdrop_image = Some(image("of the series"));
        assert_eq!(
            tag_and_kind(&episode, WIDE),
            Some(("still".to_owned(), ImageKind::Primary))
        );
    }

    #[test]
    fn an_episode_is_labelled_by_where_it_is_shown() {
        let mut episode = item(ItemKind::Episode, "The One");
        assert_eq!(label(&episode, false), "The One");
        episode.index_number = Some(3);
        assert_eq!(label(&episode, false), "3. The One");
        // Away from its season it needs its series; without one it stays as it is.
        assert_eq!(label(&episode, true), "3. The One");
        episode.series_name = Some("Some Show".to_owned());
        episode.parent_index_number = Some(2);
        assert_eq!(label(&episode, true), "Some Show\nS2:E3 · The One");
        assert_eq!(label(&episode, false), "3. The One");

        let mut season = item(ItemKind::Season, "Season 2");
        season.index_number = Some(2);
        assert_eq!(label(&season, false), "Season 2");
        assert_eq!(label(&item(ItemKind::Movie, "A Film"), true), "A Film");
    }

    #[test]
    fn progress_is_for_what_was_left_in_the_middle() {
        let mut movie = item(ItemKind::Movie, "a");
        assert_eq!(progress(&movie), None);
        movie.runtime = Some(Duration::from_secs(100));
        assert_eq!(progress(&movie), None);
        movie.user_data.resume_position = Duration::from_secs(25);
        assert_eq!(progress(&movie), Some(0.25));
        movie.user_data.resume_position = Duration::from_secs(500);
        assert_eq!(progress(&movie), Some(1.));
        movie.runtime = None;
        assert_eq!(progress(&movie), None);
    }

    #[test]
    fn a_mark_shows_before_the_server_answers() {
        let halfway = UserData {
            played: false,
            favorite: false,
            resume_position: Duration::from_secs(90),
        };
        // Watched to the end: no place to go on from any more. And the same taken back.
        let watched = marked(halfway, Mark::Watched, true);
        assert_eq!(
            (watched.played, watched.resume_position),
            (true, Duration::ZERO)
        );
        assert!(!watched.favorite);
        assert_eq!(marked(watched, Mark::Watched, false), UserData::default());
        // A favourite keeps its place.
        let liked = marked(halfway, Mark::Favourite, true);
        assert!(liked.favorite && !liked.played);
        assert_eq!(liked.resume_position, Duration::from_secs(90));
        assert_eq!(marked(liked, Mark::Favourite, false), halfway);
    }

    #[test]
    fn a_page_says_what_is_known_and_leaves_out_what_is_not() {
        assert_eq!(length(Duration::from_secs(45)), "45 s");
        assert_eq!(length(Duration::from_secs(60)), "1 min");
        assert_eq!(length(Duration::from_secs(59 * 60 + 29)), "59 min");
        assert_eq!(length(Duration::from_secs(59 * 60 + 30)), "1 h 0 min");
        assert_eq!(length(Duration::from_secs(112 * 60)), "1 h 52 min");

        let mut movie = item(ItemKind::Movie, "A film");
        movie.production_year = Some(1999);
        movie.runtime = Some(Duration::from_secs(112 * 60));
        let person = |name: &str, kind, role: Option<&str>| Person {
            // Kit is somebody the server gave no id.
            id: (name != "Kit").then(|| ItemId::from(name)),
            name: name.to_owned(),
            kind,
            role: role.map(str::to_owned),
            image: (name == "Ada").then(|| image("ada")),
        };
        let mut details = Details {
            item: movie,
            tagline: None,
            genres: vec!["Drama".to_owned(), "Mystery".to_owned()],
            community_rating: Some(7.25),
            official_rating: Some("12".to_owned()),
            people: vec![
                person("Ada", PersonKind::Actor, Some("Herself")),
                person("Grace", PersonKind::Director, None),
                person("Ben", PersonKind::Actor, None),
                person("Kit", PersonKind::Other, None),
            ],
        };
        assert_eq!(
            facts(&details),
            "1999 · 1 h 52 min · 12 · ★ 7.2 · Drama, Mystery"
        );
        assert_eq!(
            credits(&details.people),
            ["With Ada (Herself), Ben", "Directed by Grace"]
        );
        // Its cards: the film, whoever the server knows, each once, and what is like it.
        details.people.push(person("Ada", PersonKind::Writer, None));
        let cards = page_cards(&details, vec![item(ItemKind::Movie, "Another film")]);
        let said: Vec<String> = cards.iter().map(|card| label(card, true)).collect();
        assert_eq!(
            said,
            [
                "A film",
                "Ada\nas Herself",
                "Grace\nDirector",
                "Ben",
                "Another film"
            ]
        );
        assert_eq!(cards[1].kind, ItemKind::Person);
        assert_eq!(cards[1].primary_image, Some(image("ada")));
        details.people.pop();
        // Nothing known is nothing said, not a row of dots.
        (details.item.production_year, details.item.runtime) = (None, None);
        (details.community_rating, details.official_rating) = (None, None);
        details.genres.clear();
        assert_eq!(facts(&details), "");
        assert_eq!(credits(&[]), Vec::<String>::new());
    }

    #[test]
    fn an_episode_brings_the_ones_that_play_of_its_series() {
        let episode = |name: &str| {
            let mut episode = item(ItemKind::Episode, name);
            episode.playable = Some(MediaKind::Video);
            episode
        };
        // A series with something in it that does not play.
        let season = [
            episode("one"),
            item(ItemKind::Other, "a leaflet"),
            episode("two"),
            episode("three"),
        ];
        let names = |play: &Play| -> Vec<String> {
            play.items.iter().map(|item| item.name.clone()).collect()
        };
        let play = play_among(&season, &season[2]);
        assert_eq!(
            (names(&play), play.start),
            (
                vec!["one".to_owned(), "two".to_owned(), "three".to_owned()],
                1
            )
        );
        // Not in what was listed, or nothing listed at all: it plays alone.
        let stray = episode("four");
        for listed in [&season[..], &[]] {
            let play = play_among(listed, &stray);
            assert_eq!((names(&play), play.start), (vec!["four".to_owned()], 0));
        }
    }

    #[test]
    fn the_line_of_keys_says_what_enter_does_to_the_card() {
        let mut film = item(ItemKind::Movie, "film");
        film.playable = Some(MediaKind::Video);
        assert_eq!(go_word(&film), "play");
        film.user_data.resume_position = Duration::from_secs(90);
        assert_eq!(go_word(&film), "resume");
        let mut series = item(ItemKind::Series, "series");
        series.is_folder = true;
        assert_eq!(go_word(&series), "open");
        assert_eq!(go_word(&item(ItemKind::Person, "somebody")), "open");
    }

    #[test]
    fn what_went_wrong_is_said_for_a_reader_not_for_a_log() {
        let said = plainly("could not reach the server: connection refused");
        assert!(said.starts_with("The server does not answer."), "{said}");
        assert!(!said.contains("refused"));
        assert!(plainly("the server answered with HTTP 500").contains("Try again"));
        // What nothing is known about is said as it came.
        assert_eq!(plainly("something else"), "something else");
    }

    #[test]
    fn the_list_of_more_is_in_parts() {
        let parts: Vec<u8> = Opt::ALL.into_iter().map(Opt::part).collect();
        assert!(parts.is_sorted(), "{parts:?}");
        assert_eq!(Opt::Search.part(), 0);
        assert_eq!(Opt::SkipUnasked.part(), Opt::SkipAsked.part());
        // The size is among what is set, not among what is done to a card.
        assert_eq!(Opt::Size.part(), Opt::SkipAsked.part());
    }

    #[test]
    fn a_page_has_a_button_for_what_enter_will_do() {
        let said = |item: &MediaItem| -> Vec<String> {
            let acts = page_acts(item);
            acts.into_iter().map(|(_, says)| says).collect()
        };
        let mut movie = item(ItemKind::Movie, "A film");
        movie.playable = Some(MediaKind::Video);
        assert_eq!(said(&movie), ["Play", "Mark watched", "Add to favourites"]);
        movie.user_data.played = true;
        movie.user_data.favorite = true;
        assert_eq!(said(&movie), ["Play again", "Watched", "Favourite"]);
        // Left in the middle: going on leads, and starting over is offered beside it.
        movie.user_data.resume_position = Duration::from_secs(93);
        let acts = page_acts(&movie);
        assert_eq!(acts[0], (Act::Go, "Resume from 1:33".to_owned()));
        assert_eq!(acts[1], (Act::FromStart, "Play from the start".to_owned()));
        let mut series = item(ItemKind::Series, "A show");
        series.is_folder = true;
        assert_eq!(said(&series)[0], "Open");
        // What does not play here has the marks only.
        let book = item(ItemKind::Movie, "Not a film");
        assert_eq!(said(&book), ["Mark watched", "Add to favourites"]);
        // Every button has a key, and all but starting over a controller's button.
        assert_eq!(Act::FromStart.press(), ("shift-enter", None));
        assert_eq!(Act::Watched.press(), ("w", Some(pad::Button::West)));
    }

    #[test]
    fn a_list_starts_on_what_is_chosen_and_its_first_row_is_for_any() {
        let rows = ["Drama".to_owned(), "Slow".to_owned()];
        assert_eq!(row_of(&rows, None), 0);
        assert_eq!(row_of(&rows, Some("Slow")), 2);
        // Chosen once, and the library has none of it any more.
        assert_eq!(row_of(&rows, Some("Western")), 0);
        assert_eq!(picked(&rows, 0), None);
        assert_eq!(picked(&rows, 2).as_deref(), Some("Slow"));
        assert_eq!(picked(&rows, 3), None);
    }

    #[test]
    fn a_part_of_a_library_is_asked_for_underneath_it_by_kind() {
        let parent = Some(ItemId::from("library"));
        let all = listing(
            parent.clone(),
            Only::Everything,
            Some("Slow".into()),
            Some(2026),
        );
        assert_eq!((all.recursive, all.kinds.len()), (false, 0));
        assert_eq!((all.genre.as_deref(), all.year), (Some("Slow"), Some(2026)));
        let part = listing(parent.clone(), Only::Unplayed, None, Some(1994));
        assert_eq!((part.parent, part.year), (parent, Some(1994)));
        assert!(part.recursive);
        assert_eq!(part.kinds, [ItemKind::Movie, ItemKind::Series]);
        assert_eq!(part.only, Only::Unplayed);
    }

    #[test]
    fn how_libraries_are_shown_is_read_back_as_it_was_kept() {
        let kept = HashMap::from([
            (
                ItemId::from("a1"),
                (Some("Science Fiction".to_owned()), Some(1999)),
            ),
            (ItemId::from("b2"), (None, Some(2001))),
            (ItemId::from("c3"), (Some("Drama".to_owned()), None)),
        ]);
        assert_eq!(narrowed_from(&narrowed_text(&kept)), kept);
        // What is no such line says nothing, and neither does nothing at all.
        assert_eq!(narrowed_from("sideways\n\n"), HashMap::new());
        assert_eq!(narrowed_from(""), HashMap::new());
        // Which items are shown is kept by what the user reads for it.
        for only in [Only::Everything, Only::Unplayed, Only::Favorites] {
            assert_eq!(shown_from(shown_label(only)), Some(only));
        }
        assert_eq!(shown_from("sideways"), None);
    }

    #[test]
    fn the_orders_go_round_and_are_kept_by_a_name_each() {
        let mut order = Order::Name;
        let mut seen = Vec::new();
        for _ in Order::ALL {
            seen.push(order);
            // What is kept is read back as the same order.
            assert_eq!(Order::from_key(order.key()), Some(order));
            order = order.next();
        }
        assert_eq!(seen, Order::ALL);
        assert_eq!(order, Order::Name);
        // Something else in the settings is no order at all.
        assert_eq!(Order::from_key("sideways"), None);
        // By name starts at A; the others at the newest or the best.
        assert_eq!(Order::Name.query(), (SortBy::Name, false));
        assert_eq!(Order::Added.query(), (SortBy::DateAdded, true));
    }

    #[test]
    fn a_section_is_found_wherever_the_ones_before_it_put_it() {
        let sections = |counts: &[(&str, usize)]| -> Vec<(String, usize)> {
            counts
                .iter()
                .map(|(name, count)| ((*name).to_owned(), *count))
                .collect()
        };
        // Only the libraries have arrived.
        let early = sections(&[("Libraries", 3)]);
        assert_eq!(cards_of(&early, "Libraries"), Some(0..3));
        // Then what comes before them.
        let later = sections(&[("Next up", 1), ("Latest in Movies", 2), ("Libraries", 3)]);
        assert_eq!(cards_of(&later, "Next up"), Some(0..1));
        assert_eq!(cards_of(&later, "Latest in Movies"), Some(1..3));
        assert_eq!(cards_of(&later, "Libraries"), Some(3..6));
        // A section that is gone has no cards to go back to.
        assert_eq!(cards_of(&later, "Continue watching"), None);
    }

    #[test]
    fn rows_do_not_run_across_sections() {
        // Two cards, then five, then one, three to a row.
        let laid_out = rows(&[2, 5, 1], 3);
        assert_eq!(laid_out, [0..2, 2..5, 5..7, 7..8]);
        assert_eq!(rows(&[4], 2), [0..2, 2..4]);
        // An empty section takes no row.
        assert_eq!(rows(&[0, 3], 2), [0..2, 2..3]);
        assert_eq!(rows(&[], 3), [0..0; 0]);
    }

    #[test]
    fn up_and_down_keep_the_column_where_the_next_row_has_it() {
        let laid_out = rows(&[2, 5, 1], 3);
        // Down the middle column: 1, then 3, then 6; the last row has one card.
        assert_eq!(vertical(&laid_out, 1, true), Some(3));
        assert_eq!(vertical(&laid_out, 3, true), Some(6));
        assert_eq!(vertical(&laid_out, 6, true), Some(7));
        assert_eq!(vertical(&laid_out, 7, true), None);
        // And back up: from the lone card to the first of the row above.
        assert_eq!(vertical(&laid_out, 7, false), Some(5));
        // From the third column to a row of two: its last.
        assert_eq!(vertical(&laid_out, 4, false), Some(1));
        assert_eq!(vertical(&laid_out, 0, false), None);
        assert_eq!(vertical(&laid_out, 99, true), None);
    }

    #[test]
    fn the_pictures_not_shown_for_longest_go_first() {
        let shown = |times: &[u64]| -> Vec<(u64, u64)> {
            times.iter().map(|time| (*time, *time)).collect()
        };
        assert_eq!(stale(shown(&[5, 1, 9, 3, 7]), 3), [1, 3]);
        assert_eq!(stale(shown(&[5, 1, 9]), 3), [0u64; 0]);
        assert_eq!(stale(shown(&[5, 1, 9]), 10), [0u64; 0]);
        assert_eq!(stale(shown(&[2, 1]), 0), [1, 2]);
    }

    #[test]
    fn a_picture_is_known_by_how_it_starts() {
        assert_eq!(
            format(&[0xff, 0xd8, 0xff, 0xe0, 0]),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(format(b"\x89PNG\r\n\x1a\n"), Some(ImageFormat::Png));
        assert_eq!(format(b"RIFF\x10\0\0\0WEBPVP8 "), Some(ImageFormat::Webp));
        assert_eq!(format(b"GIF89a"), Some(ImageFormat::Gif));
        assert_eq!(format(b"BM\0\0"), Some(ImageFormat::Bmp));
        assert_eq!(format(b"RIFF\x10\0\0\0WAVEfmt "), None);
        assert_eq!(format(b"<html>"), None);
        assert_eq!(format(b""), None);
    }
}
