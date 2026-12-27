//! What the server has, as grids of pictures to walk through: at home, what there is to go on
//! with and the libraries; from there down through whatever opens (a library, a series, a
//! season) to what plays.

use crate::{
    answers::Asked,
    kept,
    keyboard::{Keyboard, Typed},
    server::{self, Connection, Mark, Shelves},
};
use app::field::{Changed, TextField};
use app::parts::{self, Edge, Fill};
use app::theme;
use app::{
    Icon, legend, pad,
    size::{self, NARROW, edge, sized},
};
use domain::{
    Details, ImageKind, ItemId, ItemImage, ItemKind, MediaItem, MediaKind, Page, Person,
    PersonKind, PictureFacts, UserData,
};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle,
    FontWeight, Image, ImageFormat, KeyBinding, KeyDownEvent, MouseButton, NavigationDirection,
    ObjectFit, ScrollHandle, ScrollStrategy, Stateful, Task, UniformListScrollHandle, Window,
    actions, div, img, prelude::*, px, relative, rgb, rgba, uniform_list,
};
use images::{ImageRequest, Images, blurhash};
use jellyfin::{Group, GroupId, GroupRepeat, ItemQuery, Only, SortBy};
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
/// Home's rows of what the user is in the middle of, in the server's order: a card in
/// them plays when picked. Anywhere else a card opens its page (docs/decisions/0070).
pub(crate) const GOING_ON: [&str; 2] = ["Continue watching", "Next up"];
/// How far a row of cards is from the next one's name: further than a name is from its
/// own cards.
const ROWS_APART: f32 = 28.;
/// How long the picture and the words of another card take to come in at home's top.
const HERO_FADE: Duration = Duration::from_millis(220);
/// How long the selection has to rest on a card at home before the server is asked for
/// the rest of what the top says of it: not for every card passed on the way.
const HERO_PAUSE: Duration = Duration::from_millis(350);
/// How long the selection or the pointer has to rest on a card before the server is asked
/// for what picking the card would show, ahead of the pick (docs/decisions/0072): not for
/// every card passed on the way.
const REST: Duration = Duration::from_millis(500);
/// How long the server has to have said nothing more of a change before what is shown is
/// asked for again.
const CHANGE_PAUSE: Duration = Duration::from_secs(2);

/// What picking a card would have the server asked for.
enum Ahead {
    /// The page about an item.
    About(ItemId),
    /// The first page of a level.
    Page(ItemQuery),
}
/// The key context of the grid while the board of keys is on screen for a search: no
/// bindings, every key is for the board or is typed (`keyboard`).
const TYPING: &str = "BrowseTyping";
/// The key context of the grid while a list to pick from is open over it: the keys are the
/// list's.
const CHOOSING: &str = "BrowseChoice";
/// How high a row of such a list is, and how many show at once.
const CHOICE_ROW: f32 = 44.;
const CHOICE_ROWS: usize = 10;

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
    width: 108.,
    height: 162.,
};
/// Sixteen to nine, as stills from an episode, backdrops and a library's picture are.
const WIDE: Shape = Shape {
    width: 240.,
    height: 135.,
};

/// As high as wide, and drawn round: somebody on a page about what they had a part in.
const FACE: Shape = Shape {
    width: 112.,
    height: 112.,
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

    /// Whether cards of this shape stand one under the other in a window `width` wide,
    /// each a small picture with its words beside it: the wide ones in a narrow window, a
    /// phone held upright, where a picture as wide as the screen leaves room for three
    /// of them and two side by side for no words (docs/decisions/0089).
    fn listed(self, width: f32) -> bool {
        width < NARROW && self == WIDE
    }

    /// How many times as big the cards of a row of `columns` are drawn in a window `width`
    /// wide, so that the row ends as far from the right edge as it begins from the left.
    fn wider(self, width: f32, columns: usize) -> f32 {
        // In a list a card's picture is as wide as a list's are, whatever the window.
        if self.listed(width) {
            return LIST_PICTURE / self.width;
        }
        let gaps = columns.saturating_sub(1) as f32 * GAP;
        ((width - 2. * edge(width) - gaps) / columns.max(1) as f32 / self.width).max(least(width))
    }

    /// How many cards fit side by side in a window `width` wide. Never none.
    fn columns(self, width: f32) -> usize {
        if self.listed(width) {
            return 1;
        }
        let room = width - 2. * edge(width) + GAP;
        ((room / (self.width * least(width) + GAP)).floor() as usize).max(1)
    }

    /// How many times as big a card of a row that goes sideways is drawn in a window
    /// `width` wide. A poster is bigger there than in a grid, where there are more of them
    /// to a window. In a narrow window, a phone held upright, it is as many as say that
    /// the row goes on: two wide ones and part of a third, three posters and part of a
    /// fourth.
    fn in_row(self, width: f32) -> f32 {
        let most = if self == POSTER { IN_ROW } else { 1. };
        if width >= NARROW {
            return most;
        }
        let showing: f32 = if self == WIDE { 2.3 } else { 3.3 };
        let room = width - edge(width) - showing.floor() * GAP;
        (room / showing / self.width).min(most)
    }
}

/// How small a card of a grid may be drawn, of its shape, for one more to fit: in a narrow
/// window somewhat smaller, so that a phone held upright has three posters across.
fn least(width: f32) -> f32 {
    if width < NARROW { 0.85 } else { 1. }
}

/// How wide the picture of a card is that has its words beside it, in a list downward,
/// and how high such a card's row is in a grid.
const LIST_PICTURE: f32 = 128.;
const LIST_ROW: f32 = 88.;
/// Room for two lines of a name, each this high.
const NAME_HEIGHT: f32 = 2. * NAME_LINE;
const NAME_LINE: f32 = 20.;
const GAP: f32 = 12.;
/// How high the bar across the top is.
const BAR: f32 = 64.;
/// And the one along the bottom of a narrow window: a sign over a word.
const TABS: f32 = 56.;
/// How round the corners of a picture are.
const CORNER: f32 = 8.;
/// How many times a poster's shape it is drawn in a row that goes sideways, where there
/// are fewer of them to a window than a grid has.
const IN_ROW: f32 = 4. / 3.;
/// A window at least this high has, at home, what the selection is on across its top.
const HERO_FROM: f32 = 440.;

/// How many items are asked for at a time.
const PAGE: usize = 100;
/// What a search looks for, each kind in a row of its own under this name, and how many of
/// a kind it shows.
// ponytail: the first two dozen of each, by name, as the server's own page does it; who
// wants the rest types more of the name. People are not searched for: the server lists
// them elsewhere (`/Persons`).
const FOUND: [(&str, ItemKind); 3] = [
    ("Movies", ItemKind::Movie),
    ("Shows", ItemKind::Series),
    ("Episodes", ItemKind::Episode),
];
const FOUND_OF_EACH: usize = 24;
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
pub(crate) fn format(picture: &[u8]) -> Option<ImageFormat> {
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

/// What the player calls what it plays: an episode by its series, and under it (after a
/// new line) where in it the episode is and its own name, which alone says little
/// ("Pilot").
pub(crate) fn playing_title(item: &MediaItem) -> String {
    label(item, true)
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
        // Away from its series a season says whose it is: "Season 2" alone is anybody's.
        (ItemKind::Season, Some(series)) if home => format!("{series}\n{}", item.name),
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

/// Puts `fresh`, the next of a level's cards as the server has them now, over the cards
/// that stand in their places, `placed` being how many were put so already. Cards after
/// those stay: there may be more of them than `fresh` has.
fn place(cards: &mut Vec<MediaItem>, placed: &mut usize, fresh: Vec<MediaItem>) {
    let end = (*placed + fresh.len()).min(cards.len());
    let came = fresh.len();
    cards.splice(*placed..end, fresh);
    *placed += came;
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

/// The cards as they are laid out, for the keys to go through. Each section is given by
/// how many cards it has and how many of them stand in a row; what comes back is which
/// cards each row holds.
fn rows_by(sections: &[(usize, usize)]) -> Vec<Range<usize>> {
    let mut rows = Vec::new();
    let mut first = 0;
    for (count, columns) in sections {
        let end = first + count;
        while first < end {
            let next = first.saturating_add(*columns).min(end);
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
pub(crate) type Fetch = Box<dyn Fn(ImageRequest) -> Fetching>;

/// The pictures of `connection`'s server: fetched from it, and kept where pictures are
/// kept, for the next time one is wanted.
pub(crate) fn pictures(connection: &Connection, cx: &App) -> Result<Rc<Images<Fetch>>, String> {
    let cache = kept::pictures(cx)?;
    let server = connection.clone();
    let fetch: Fetch = Box::new(move |request| Box::pin(server.image(request)));
    Ok(Rc::new(Images::new(
        connection.server_id.clone(),
        cache,
        fetch,
    )))
}

/// Which picture: the item it belongs to, which of its pictures, its tag, and whether it
/// is the big one that goes across the window. Two seasons showing their series' picture
/// show the same one.
type PictureKey = (ItemId, ImageKind, String, bool);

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
    /// What a search found of each kind, by the kind's name and how many of `items` are of
    /// it: they stand in that order.
    found: Vec<(String, usize)>,
    items: Vec<MediaItem>,
    /// What was asked of the server for the first page of those, and how many of them,
    /// from the first, the asking under way has brought. Asked the same way again, the
    /// rest stays in its place until what is new comes for it.
    listed: Option<ItemQuery>,
    placed: usize,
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
    /// How many of the page's cards are what is in the item: a series' seasons, a season's
    /// episodes. They come right after the item's own.
    inside: usize,
    /// The episode of the page's series that comes next for the user: what enter plays.
    next: Option<MediaItem>,
    /// Which of the page's buttons the keys are on, while the selection is on the page's
    /// own card: the one enter is for, until left and right went to another.
    act: Act,
    /// What the page's item is in, from the nearest out: the library that holds it among
    /// them, which the bar shows the user to be in.
    within: Vec<ItemId>,
    /// Where a page is scrolled to.
    page_scroll: ScrollHandle,
    /// Where each row that goes sideways is scrolled to, by the name of its section: at
    /// home and on a page.
    rows: HashMap<String, ScrollHandle>,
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
            found: Vec::new(),
            items: Vec::new(),
            listed: None,
            placed: 0,
            total: None,
            problem: None,
            sortable: false,
            genre: None,
            year: None,
            person: None,
            playlist: false,
            about: None,
            details: None,
            inside: 0,
            within: Vec::new(),
            next: None,
            act: Act::Go,
            page_scroll: ScrollHandle::new(),
            rows: HashMap::new(),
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

/// The cards of a page: the item, what is in it, the first of its people, each of them once
/// (by the first part the server lists them with), and what is like the item.
fn page_cards(details: &Details, inside: Vec<MediaItem>, alike: Vec<MediaItem>) -> Vec<MediaItem> {
    let mut people: Vec<MediaItem> = Vec::new();
    for card in details.people.iter().filter_map(person_card) {
        if people.len() < PEOPLE && people.iter().all(|other| other.id != card.id) {
            people.push(card);
        }
    }
    std::iter::once(details.item.clone())
        .chain(inside)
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

/// How fine a picture is, by the name people know that by; a film cut wide is as fine as
/// its width says.
fn fine(picture: &PictureFacts) -> &'static str {
    match (picture.width, picture.height) {
        (3800.., _) | (_, 2000..) => "4K",
        (2500.., _) | (_, 1400..) => "1440p",
        (1900.., _) | (_, 1000..) => "1080p",
        (1260.., _) | (_, 700..) => "720p",
        _ => "SD",
    }
}

/// The line under a name, on its page and at home's top: how it is rated, the year, how
/// long, for whom, and once the server has said the rest (`details`), how fine its
/// picture is where that is worth a word, and what kind of thing it is.
fn facts_line(item: Option<&MediaItem>, details: Option<&Details>) -> Div {
    let mut facts = div()
        .debug_selector(|| "facts".to_owned())
        .flex()
        .flex_wrap()
        .items_center()
        .gap(sized(10.))
        .text_size(sized(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_SOFT));
    if let Some(rating) = details.and_then(|details| details.community_rating) {
        facts = facts.child(
            div()
                .flex()
                .items_center()
                .gap(sized(3.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(theme::VOLT))
                .child(Icon::Star.sized(14., theme::VOLT))
                .child(format!("{rating:.1}")),
        );
    }
    if let Some(item) = item {
        facts = facts
            .children(item.production_year.map(|year| year.to_string()))
            .children(item.runtime.map(length));
    }
    if let Some(details) = details {
        // Only what is finer than most has a badge: the rest is at the page's foot.
        let picture = details.picture.as_ref();
        let sharp = picture.map(fine).filter(|fine| *fine == "4K");
        let range = picture.and_then(|picture| picture.range.clone());
        facts = facts
            .children(details.official_rating.clone().map(parts::badge))
            .children(sharp.map(parts::badge))
            .children(range.map(parts::badge))
            .children((!details.genres.is_empty()).then(|| details.genres.join(", ")));
    }
    facts
}

/// What a page says of its item at its foot, each with what it is: who made it, and what
/// its file holds. Who is in it has a row of faces, and its genres stand at the top.
fn about_facts(details: &Details) -> Vec<(&'static str, String)> {
    let made = |kind: PersonKind| {
        let names = details.people.iter().filter(|person| person.kind == kind);
        let names: Vec<&str> = names.take(8).map(|person| person.name.as_str()).collect();
        names.join(", ")
    };
    let languages = |codes: &[String]| {
        let named: Vec<&str> = codes
            .iter()
            .map(|code| app::tracks::language(code))
            .collect();
        named.join(", ")
    };
    let picture = details
        .picture
        .as_ref()
        .map(|picture| match &picture.range {
            Some(range) => format!("{} · {range}", fine(picture)),
            None => fine(picture).to_owned(),
        });
    [
        ("Directed by", made(PersonKind::Director)),
        ("Written by", made(PersonKind::Writer)),
        ("Studio", details.studios.join(", ")),
        ("Video", picture.unwrap_or_default()),
        ("Audio", languages(&details.audio_languages)),
        ("Subtitles", languages(&details.subtitle_languages)),
    ]
    .into_iter()
    .filter(|(_, said)| !said.is_empty())
    .collect()
}

/// Who is in it and who made it, a line per kind of part.
// What a scripted run says of a page.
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

/// Something in the bar that the keys can be on (docs/decisions/0081), in the order they
/// stand there: up from the first row leads onto it. The bar is along the top, and in a
/// narrow window along the bottom (docs/decisions/0087), where it has fewer things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarItem {
    Home,
    /// A library by its name: home's card at that place.
    Library(usize),
    /// All the libraries as one thing, in the bar along the bottom: the way to the list
    /// of them.
    Libraries,
    /// The sign of the group watched with.
    Together,
    Search,
    /// The face: the list of what else there is.
    More,
}

impl BarItem {
    /// What a run names it by.
    fn name(self) -> String {
        match self {
            Self::Home => "home".to_owned(),
            Self::Library(at) => format!("library-{at}"),
            Self::Libraries => "libraries".to_owned(),
            Self::Together => "together".to_owned(),
            Self::Search => "search".to_owned(),
            Self::More => "more".to_owned(),
        }
    }
}

/// One of the things to do with what a page is about: a button there. Left and right go
/// from one to the next while the selection is on the page's own card.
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
fn page_acts(item: &MediaItem, next: Option<&MediaItem>) -> Vec<(Act, String)> {
    let left = item.user_data.resume_position.as_secs();
    let mut acts = Vec::new();
    let plays = item.playable == Some(MediaKind::Video);
    if let Some(next) = next {
        // A series goes on where the user stands in it; its seasons are the row beneath.
        let number = |number: Option<i32>| number.map_or_else(|| "?".to_owned(), |n| n.to_string());
        let word = if next.user_data.resume_position.is_zero() {
            "Play"
        } else {
            "Resume"
        };
        let (season, episode) = (number(next.parent_index_number), number(next.index_number));
        acts.push((Act::Go, format!("{word} S{season}:E{episode}")));
    } else if item.is_folder && !matches!(item.kind, ItemKind::Series | ItemKind::Season) {
        // What a series or a season holds is the row beneath; a collection's is a grid.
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

/// Whether picking a card of `item` plays it, by where the card is: on a page (`on_page`,
/// which says whether it is the page's own card or an episode of its season), in a
/// playlist, or at home in the row called `row`. Anywhere else a card opens its page.
fn plays_when_picked(
    item: &MediaItem,
    on_page: Option<bool>,
    playlist: bool,
    row: Option<&str>,
) -> bool {
    let video = !item.is_folder && item.playable == Some(MediaKind::Video);
    video
        && match on_page {
            Some(held) => held,
            None => playlist || row.is_some_and(|row| GOING_ON.contains(&row)),
        }
}

/// What playing `item` is called, in a word: `open` for what does not play.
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
pub(crate) fn plainly(problem: &str) -> String {
    let about = |words: &str| problem.contains(words);
    let said = if about("could not reach the server") {
        "The server does not answer. Check that it is running, and that this machine is on \
         its network."
    } else if about("rejected the credentials") {
        "The server no longer takes this sign-in. Sign out and in again: the way to that is \
         under who is signed in, at the top."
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
    /// The groups there are to watch with, each to join, and first the way to start one
    /// (docs/decisions/0071).
    Together,
    /// What there is to do about the group this user is in.
    Group,
    /// The libraries, each to go to: what the bar along the bottom of a narrow window
    /// has for them (docs/decisions/0087). Its rows are all it has, with none before
    /// them for "any".
    Libraries,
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
    /// While a group this user is in plays something: the card is put after what plays.
    // ponytail: what plays by itself only, a movie or an episode. A series, a season or a
    // playlist whole when somebody asks.
    PlayNext,
    /// Or after everything the group has to play.
    PlayLast,
    /// Watching with others: the way to the groups, or to the one this user is in.
    Together,
    /// Everything there is to set, on a screen of its own (docs/decisions/0073).
    Settings,
    /// What the keys do, said along the bottom from here on, or no longer: where that is
    /// found by somebody who does not know its key (docs/decisions/0067).
    Keys,
    Switch,
    SignOut,
}

impl Opt {
    const ALL: [Self; 12] = [
        Self::Search,
        Self::Letter,
        Self::Filter,
        Self::Order,
        Self::FromStart,
        Self::PlayNext,
        Self::PlayLast,
        Self::Together,
        Self::Settings,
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
            Self::PlayNext => "Play next",
            Self::PlayLast => "Play last",
            Self::Together => "Watch together",
            Self::Settings => "Settings",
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
            Self::FromStart | Self::PlayNext | Self::PlayLast => 2,
            Self::Together => 3,
            Self::Settings | Self::Keys => 4,
            Self::Switch | Self::SignOut => 5,
        }
    }
}

impl Pick {
    /// Whether the list asks before something is done, and is no list to pick from: it
    /// stands in the middle of the screen then.
    fn asks(self) -> bool {
        matches!(self, Self::SignOut | Self::MarkAll(_))
    }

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
            Self::Together => START_GROUP,
            // Nothing happens here either: the way out is a row further down.
            Self::Group => "Stay in the group",
            // None: `Choice::names`.
            Self::Libraries => "",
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
            Self::Together => "Watch together",
            Self::Group => "Watching together",
            Self::Libraries => "Libraries",
        }
    }
}

/// The rows of the lists about watching together.
const START_GROUP: &str = "Start a group";
const LEAVE_GROUP: &str = "Leave the group";
const WATCH_WITH_GROUP: &str = "Watch what the group plays";
const SHUFFLE_GROUP: &str = "Shuffle";
const REPEAT_GROUP: &str = "Repeat";

/// How a group goes on, as the row for it says it.
fn repeat_word(repeat: GroupRepeat) -> &'static str {
    match repeat {
        GroupRepeat::Off => "Off",
        GroupRepeat::All => "All",
        GroupRepeat::One => "One",
    }
}

/// The way after `repeat`, which picking the row goes on to, and round.
fn repeat_after(repeat: GroupRepeat) -> GroupRepeat {
    match repeat {
        GroupRepeat::Off => GroupRepeat::All,
        GroupRepeat::All => GroupRepeat::One,
        GroupRepeat::One => GroupRepeat::Off,
    }
}

/// The group this user watches with, as the grid says it (docs/decisions/0071).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Watching {
    pub name: String,
    /// Who is in it, this user too.
    pub members: Vec<String>,
    /// The group plays something and this user does not watch it: there is a way back.
    pub apart: bool,
    /// While the group plays something: whether in an order that was drawn, and how it
    /// goes on. Things can be added to what it plays then.
    pub order: Option<(bool, GroupRepeat)>,
}

impl Watching {
    /// Who else is in it, in words: "with ada and bo", or that nobody is yet.
    pub(crate) fn with(&self, me: &str) -> String {
        let others: Vec<&str> = self.members.iter().map(String::as_str).collect();
        let others: Vec<&str> = others.into_iter().filter(|name| *name != me).collect();
        match others.split_last() {
            None => "Nobody else is here yet".to_owned(),
            Some((one, [])) => format!("With {one}"),
            Some((last, rest)) => format!("With {} and {last}", rest.join(", ")),
        }
    }
}

/// A group there is to join, as a row of the list says it: its name and who is in it.
fn group_row(group: &Group) -> String {
    if group.members.is_empty() {
        group.name.clone()
    } else {
        format!("{} · {}", group.name, group.members.join(", "))
    }
}

/// What the user asked for about watching together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Together {
    Start,
    Join(GroupId),
    Leave,
    /// Back to what the group plays, after having left it playing.
    Rejoin,
    /// This item into what the group has to play: after what plays now, or after all.
    Add {
        item: ItemId,
        name: String,
        next: bool,
    },
    Shuffle(bool),
    Repeat(GroupRepeat),
}

impl EventEmitter<Together> for Browse {}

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
        let first = (self.of != Pick::Libraries).then(|| self.of.first().to_owned());
        Some(first.into_iter().chain(rows.iter().cloned()).collect())
    }

    /// The last of its rows, counted from none.
    fn last(&self) -> usize {
        let rows = self.rows.as_ref().map_or(0, Vec::len);
        if self.of == Pick::Libraries {
            rows.saturating_sub(1)
        } else {
            rows
        }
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
    /// To what there is to set, and back here from it.
    Settings,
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
    shelves: Shelves,
    /// Replaced when home is asked for again.
    home_loading: Task<()>,
    /// What the server said in full of cards the selection rested on at home, for the top
    /// to say how each is rated and what kind of thing it is.
    // ponytail: never forgotten while the program runs, a few hundred bytes a card. Keep
    // the last hundred if somebody ever rests on thousands.
    known: HashMap<ItemId, Details>,
    /// Replaced when the selection moves on.
    asking_about: Task<()>,
    /// What picking the card the selection rests on would show is asked for ahead by
    /// this; replaced when the selection moves on.
    resting: Task<()>,
    /// The same for the card the pointer is over, and which card that is.
    pointing: (usize, Task<()>),
    /// Waits for the server to be done saying that something changed.
    hearing: Task<()>,
    /// How many pixels a length of one is drawn with, as the window last said.
    dots: f32,
    /// Whose picture home's top shows, and the picture as far as it has come; and the one
    /// it showed before, which stays under the next while that comes in.
    hero_shown: Option<(ItemId, Option<Arc<Image>>)>,
    hero_under: Option<Arc<Image>>,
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
    /// The group this user watches with. Said from outside: the grid only shows it.
    watching: Option<Watching>,
    /// The groups the server listed when the list of them was last opened, in its rows'
    /// order.
    groups: Vec<Group>,
    /// The board of keys, while somebody types what to search for with a controller.
    keyboard: Option<Keyboard>,
    /// Where what is searched for is typed. One for every search: it has the text of the
    /// one that is looked at.
    search_field: Entity<TextField>,
    /// The keys are in that field, not on what was found: left and right go through its
    /// text, and no card is lit (docs/decisions/0064).
    in_box: bool,
    /// The keys are on the bar along the top, on this: no card is lit then either.
    on_bar: Option<BarItem>,
    /// Where home, which is longer than a window, is scrolled to.
    home_scroll: ScrollHandle,
    /// As of the last render: there is a selection to see (`parts::selecting`), which a
    /// finger has none of, and the window is a narrow one, a phone held upright, with
    /// its bar along the bottom (docs/decisions/0087).
    selecting: bool,
    narrow: bool,
    /// How far along the bar's places are, where they do not all fit, and which of them
    /// was last brought into view: the one the keys are on, or the one the user is at.
    places_scroll: ScrollHandle,
    place_shown: Option<usize>,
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
    /// And how wide the window was, in the lengths this is written in.
    width: f32,
    /// The selection went to a card that its row has yet to bring into view.
    reveal: bool,
    focus: FocusHandle,
}

impl Browse {
    pub(crate) fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        let (images, trouble) = match pictures(&connection, cx) {
            Ok(images) => (Some(images), None),
            Err(problem) => (None, Some(problem)),
        };
        // What earlier runs kept of the server's answers, cut back to size out of the way.
        let tidying = connection.tidy();
        cx.spawn(async move |_, _| tidying.await).detach();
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
            known: HashMap::new(),
            asking_about: Task::ready(()),
            resting: Task::ready(()),
            pointing: (0, Task::ready(())),
            hearing: Task::ready(()),
            dots: 1.,
            hero_shown: None,
            hero_under: None,
            order: Order::Name,
            only: Only::Everything,
            narrowed: HashMap::new(),
            choice: None,
            watching: None,
            groups: Vec::new(),
            keyboard: None,
            search_field,
            in_box: false,
            home_scroll: ScrollHandle::new(),
            selecting: true,
            narrow: false,
            places_scroll: ScrollHandle::new(),
            place_shown: None,
            sending_for_series: Task::ready(()),
            marks_to_send: VecDeque::new(),
            marking: false,
            pictures: HashMap::new(),
            shown: 0,
            columns: 1,
            wider: 1.,
            width: 960.,
            reveal: false,
            focus: cx.focus_handle(),
            on_bar: None,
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
            Pick::Together => return self.choose_group(cx),
            Pick::Libraries => {
                let libraries = &self.levels[0].items;
                let rows = libraries.iter().map(|library| library.name.clone());
                let here = self.here();
                let at = here.and_then(|here| libraries.iter().position(|one| one.id == *here));
                self.list(of, rows.collect(), None, cx);
                // On the one the user is in, which has the tick.
                if let Some(choice) = &mut self.choice {
                    (choice.selected, choice.current) = (at.unwrap_or(0), at);
                }
                return;
            }
            Pick::Group => {
                let Some(watching) = &self.watching else {
                    return self.choose_group(cx);
                };
                let back = watching.apart.then_some(WATCH_WITH_GROUP);
                // What it plays through, while it plays something; leaving is the last.
                let order = watching.order.map(|_| [SHUFFLE_GROUP, REPEAT_GROUP]);
                let rows = back.into_iter().chain(order.into_iter().flatten());
                let rows: Vec<String> = rows.chain([LEAVE_GROUP]).map(str::to_owned).collect();
                let last = order.map(|_| rows.len());
                self.list(of, rows, None, cx);
                if let Some(choice) = &mut self.choice {
                    choice.parts = last.into_iter().collect();
                }
                return;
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
            Pick::Options
            | Pick::SignOut
            | Pick::MarkAll(_)
            | Pick::Together
            | Pick::Group
            | Pick::Libraries => return,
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

    /// Opens the list of the groups there are to watch with, and asks the server which
    /// those are. Its first row starts one, and is there before the server answers.
    fn choose_group(&mut self, cx: &mut Context<Self>) {
        let asking = self.connection.groups();
        let loading = cx.spawn(async move |this, cx| {
            let answer = asking.await;
            this.update(cx, |this, cx| {
                let Some(choice) = &mut this.choice else {
                    return;
                };
                match answer {
                    Ok(groups) => {
                        choice.rows = Some(groups.iter().map(group_row).collect());
                        this.groups = groups;
                    }
                    Err(problem) => choice.problem = Some(problem),
                }
                cx.notify();
            })
            .ok();
        });
        self.choice = Some(Choice {
            of: Pick::Together,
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

    /// Says which group this user watches with now, or that it is none: shown in the bar
    /// and in the list of more. A list about the group that is open is of how it was.
    pub(crate) fn set_watching(&mut self, watching: Option<Watching>, cx: &mut Context<Self>) {
        if self.watching == watching {
            return;
        }
        // The list about the group stays where its rows do: they say how the group plays
        // now, which is what was asked for there.
        let rows = |watching: &Watching| (watching.apart, watching.order.is_some());
        let was = self.watching.as_ref().map(rows);
        let stays = was.is_some() && was == watching.as_ref().map(rows);
        self.watching = watching;
        let about_it = |choice: &mut Choice| match choice.of {
            Pick::Together => true,
            Pick::Group => !stays,
            _ => false,
        };
        self.choice.take_if(about_it);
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
        // The rows about a card are about the one the selection is on. With none to see,
        // a finger's, that is a page's own (`choose_option` puts it there), and elsewhere
        // there are no such rows.
        let card = self.selecting || level.about.is_some();
        let playable = |item: &MediaItem| card && item.playable.is_some();
        Opt::ALL
            .into_iter()
            .filter(|option| match option {
                Opt::Search | Opt::Together | Opt::Settings | Opt::Switch | Opt::SignOut => true,
                Opt::Keys => platform::keyboard(),
                Opt::Letter => level.sortable && self.order == Order::Name,
                Opt::Filter | Opt::Order => level.sortable,
                Opt::FromStart => self.card_item(level.selected).is_some_and(playable),
                Opt::PlayNext | Opt::PlayLast => {
                    let plays = |watching: &Watching| watching.order.is_some();
                    self.watching.as_ref().is_some_and(plays)
                        && self.card_item(level.selected).is_some_and(playable)
                }
            })
            .collect()
    }

    /// Opens the list of those, for a key.
    fn choose_option(&mut self, cx: &mut Context<Self>) {
        // Not while searching: every key there is for what is searched for.
        if self.level().search.is_none() {
            self.more(cx);
        }
    }

    /// Opens the list of those.
    fn more(&mut self, cx: &mut Context<Self>) {
        if !self.selecting && self.level().about.is_some() {
            self.level_mut().selected = 0;
        }
        let options = self.options();
        let rows = options.iter().skip(1).map(|option| match option {
            // How each is now, as the line at the top says it, which a narrow window has
            // no room for.
            Opt::Filter => self.filter_label(),
            Opt::Order => self.sort_label(),
            // And with whom, where it is with somebody.
            Opt::Together => match &self.watching {
                Some(watching) => format!("Watching together: {}", watching.name),
                None => option.label().to_owned(),
            },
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

    /// Does `picked`, which the row of the list of more that was picked said.
    fn option(&mut self, picked: Option<Opt>, cx: &mut Context<Self>) {
        cx.notify();
        match picked.unwrap_or(Opt::Search) {
            Opt::Search => self.search(cx),
            Opt::Letter => self.choose(Pick::Letter, cx),
            Opt::Filter => self.choose(Pick::Filter, cx),
            Opt::Order => self.choose(Pick::Order, cx),
            Opt::FromStart => self.open(self.level().selected, true, cx),
            Opt::PlayNext | Opt::PlayLast => {
                if let Some(item) = self.card_item(self.level().selected) {
                    cx.emit(Together::Add {
                        item: item.id.clone(),
                        name: item.name.clone(),
                        next: picked == Some(Opt::PlayNext),
                    });
                }
            }
            Opt::Together => self.choose(Pick::Group, cx),
            Opt::Settings => cx.emit(Leave::Settings),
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
        if self.choice.is_some() {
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
        let at_once = self.plays_at_once(level.selected);
        // In the search's field no card is lit: the first press goes to what was found.
        let in_box = searching && self.in_box;
        // A controller's button, a key, what they do, and whether they do it here.
        let all = [
            (
                Some(B::Accept),
                Some("enter"),
                if in_box {
                    "to what was found"
                } else if at_once {
                    card.map_or("open", go_word)
                } else {
                    "open"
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
                // Where the card itself does not open its page already.
                page && !on_page && !in_box && at_once,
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
        choice.selected = if last { choice.last() } else { 0 };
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
            // Where rows go sideways, the next of them is as far as that goes.
            if self.in_rows() {
                return self.updown(down, cx);
            }
            let target = step(self.level().selected, 3 * self.columns);
            return self.select(target, cx);
        };
        choice.selected = step(choice.selected, CHOICE_ROWS - 1).min(choice.last());
        choice
            .scroll
            .scroll_to_item(choice.selected, ScrollStrategy::Center);
        cx.notify();
    }

    /// Moves along the list that is open.
    fn choice_move(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(choice) = &mut self.choice else {
            return;
        };
        choice.selected = if down {
            (choice.selected + 1).min(choice.last())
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
            Pick::Libraries => return self.go_to_library(choice.selected, cx),
            Pick::Filter => (level.genre, level.year) = (None, None),
            Pick::Genre => level.genre = picked,
            Pick::Year => level.year = picked.and_then(|year| year.parse().ok()),
            Pick::Letter => return self.jump(picked, cx),
            Pick::Options => {
                let picked = choice.options.get(choice.selected).copied();
                return self.option(picked, cx);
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
            Pick::Together => {
                // The first row starts one; the others are the groups, as they were listed.
                let asked = match choice.selected.checked_sub(1) {
                    None => Some(Together::Start),
                    Some(row) => self.groups.get(row).map(|group| Together::Join(group.id)),
                };
                if let Some(asked) = asked {
                    cx.emit(asked);
                }
                return cx.notify();
            }
            Pick::Group => {
                let order = self.watching.as_ref().and_then(|watching| watching.order);
                let asked = match (picked.as_deref(), order) {
                    (Some(LEAVE_GROUP), _) => Some(Together::Leave),
                    (Some(WATCH_WITH_GROUP), _) => Some(Together::Rejoin),
                    (Some(SHUFFLE_GROUP), Some((shuffled, _))) => {
                        Some(Together::Shuffle(!shuffled))
                    }
                    (Some(REPEAT_GROUP), Some((_, repeat))) => {
                        Some(Together::Repeat(repeat_after(repeat)))
                    }
                    _ => None,
                };
                // How the group plays changes under the eyes: the list stays, on that
                // row, and says how it is once the group has it.
                if let Some(Together::Shuffle(_) | Together::Repeat(_)) = asked {
                    self.choose(Pick::Group, cx);
                    if let Some(again) = &mut self.choice {
                        again.selected = choice.selected;
                    }
                }
                if let Some(asked) = asked {
                    cx.emit(asked);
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

    /// The list that is open, if one is: a panel under what opened it, or, where it asks
    /// something, in the middle of the screen.
    fn choice_list(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let choice = self.choice.as_ref()?;
        if choice.of.asks() {
            return Some(self.question(choice, cx));
        }
        let words = |words: String, wrong: bool| {
            div()
                .px(sized(12.))
                .py(sized(10.))
                .text_size(sized(14.))
                .text_color(if wrong {
                    rgb(theme::WRONG)
                } else {
                    rgb(theme::TEXT_QUIET)
                })
                .child(words)
                .into_any_element()
        };
        let times = size::times(window);
        let width = f32::from(window.viewport_size().width) / times;
        let height = f32::from(window.viewport_size().height) / times;
        // Under who is signed in for what else there is, and under a library's choices
        // for those.
        let menu = choice.of == Pick::Options;
        // In a narrow window a list comes up from the bar along the bottom, which is
        // what opened it or is near the thumb that did.
        let sheet = width < NARROW;
        let top = match (sheet, menu) {
            (true, _) => 24.,
            (false, true) => BAR - 4.,
            (false, false) => BAR + 68.,
        };
        let under = if sheet { TABS + 8. } else { 40. };
        // More rows than show: said, since nothing else tells that the list goes on.
        let rows = choice.names().map_or(0, |names| names.len());
        // No more of them than the window has room for under what the list is of.
        let over = if menu { 84. } else { 36. };
        let room =
            (((height - top - over - under) / CHOICE_ROW).floor() as usize).clamp(3, CHOICE_ROWS);
        let goes_on = (rows > room).then(|| format!("{rows} in all"));
        // Over the rows: who is signed in, and to which server, or what the list is of.
        let head = if menu {
            let (server, user) = self.connection.who();
            let server = match server.split_once("://") {
                Some((_, address)) => address.to_owned(),
                None => server,
            };
            div()
                .px(sized(12.))
                .pt(sized(8.))
                .pb(sized(10.))
                .flex()
                .items_center()
                .gap(sized(12.))
                .child(parts::face(&user, 44.))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .text_size(sized(18.))
                                .font_weight(FontWeight::BOLD)
                                .child(user),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(sized(13.))
                                .text_color(rgb(theme::TEXT_QUIET))
                                .child(server),
                        ),
                )
        } else {
            // A group says which it is, and with whom.
            let title = match (choice.of, &self.watching) {
                (Pick::Group, Some(watching)) => {
                    let with = watching.with(&self.connection.who().1);
                    format!("{} · {with}", watching.name)
                }
                _ => choice.of.title().to_owned(),
            };
            parts::group(title)
                .flex()
                .justify_between()
                .gap(sized(8.))
                .children(goes_on.map(|goes_on| div().flex_none().child(goes_on)))
        };
        let body = match (&choice.problem, choice.names()) {
            (Some(problem), _) => words(plainly(problem), true),
            (None, None) => words("Asking the server".to_owned(), false),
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
            parts::panel()
                .absolute()
                .map(|panel| {
                    if sheet {
                        panel
                            .bottom(sized(under))
                            .left(sized(12.))
                            .right(sized(12.))
                    } else {
                        panel
                            .top(sized(top))
                            .right(sized(edge(width)))
                            .w(sized((width - 24.).min(if menu { 328. } else { 300. })))
                    }
                })
                // A click here is for the list, not for the cards behind it.
                .occlude()
                .debug_selector(|| "choice".to_owned())
                .child(head)
                .children(menu.then(parts::rule))
                .child(body),
        )
    }

    /// A list that asks before something is done that is not undone: in the middle of the
    /// screen, its answers side by side, the one that leaves things as they are first.
    fn question(&self, choice: &Choice, cx: &mut Context<Self>) -> Div {
        let asked = choice.of.title();
        let (title, more) = match asked.split_once("? ") {
            Some((title, more)) => (format!("{title}?"), Some(more)),
            None => (asked.to_owned(), None),
        };
        let answers = choice.names().unwrap_or_default();
        let answers = answers.into_iter().enumerate().map(|(row, answer)| {
            let fill = match (row, choice.of) {
                (0, _) => Fill::Plain,
                // What costs something to take back says so by its colour.
                (_, Pick::SignOut) => Fill::Wrong,
                _ => Fill::White,
            };
            let button = parts::button(("answer", row), fill)
                .debug_selector(move || format!("answer-{row}"))
                .child(answer)
                .on_hover(cx.listener(move |this, over, window, cx| {
                    this.point_in_choice(row, *over && parts::selecting(window), cx);
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(choice) = &mut this.choice {
                        choice.selected = row;
                    }
                    this.choice_pick(cx);
                }));
            parts::ringed(button, row == choice.selected, 8.)
        });
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                parts::panel()
                    .w(sized(420.))
                    .max_w(relative(0.9))
                    .p(sized(24.))
                    .flex()
                    .flex_col()
                    .gap(sized(8.))
                    // A click here is for the question, not for what is behind it.
                    .occlude()
                    .debug_selector(|| "choice".to_owned())
                    .child(
                        div()
                            .text_size(sized(20.))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .children(more.map(|more| div().text_color(rgb(theme::TEXT_SOFT)).child(more)))
                    .child(
                        div()
                            .pt(sized(16.))
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap(sized(14.))
                            .children(answers),
                    ),
            )
    }

    fn choice_rows(
        &self,
        names: &[String],
        rows: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let choice = self.choice.as_ref();
        let of = choice.map(|choice| choice.of);
        let selected = choice.map(|choice| choice.selected);
        let current = choice.and_then(|choice| choice.current);
        let begins = choice
            .map(|choice| choice.parts.clone())
            .unwrap_or_default();
        let options = choice
            .map(|choice| choice.options.clone())
            .unwrap_or_default();
        // What "Play from the start" is of, which the list covers part of.
        let card = self.card_item(self.level().selected);
        let card = card.map(|item| item.name.clone()).unwrap_or_default();
        rows.filter_map(|index| {
            let name = names.get(index)?.clone();
            let option = options.get(index).copied();
            // What stands at the row's end: how the thing is set now, shown as what it
            // is, a switch or the steps themselves, each to click with the list staying.
            let mut end: Vec<AnyElement> = Vec::new();
            // And before its words, a sign of what the row is for.
            let (icon, name) = match (of, option) {
                (_, Some(option)) => {
                    let icon = match option {
                        Opt::Search => Icon::Search,
                        Opt::Letter => Icon::Down,
                        Opt::Filter => Icon::Filter,
                        Opt::Order => Icon::Sort,
                        Opt::FromStart => Icon::Again,
                        Opt::PlayNext => Icon::Next,
                        Opt::PlayLast => Icon::Plus,
                        Opt::Together => Icon::Users,
                        Opt::Settings => Icon::Options,
                        Opt::Keys => Icon::Keys,
                        Opt::Switch => Icon::User,
                        Opt::SignOut => Icon::Leave,
                    };
                    let name = match option {
                        Opt::Keys => {
                            end.push(legend::cap(legend::KEY).into_any_element());
                            name
                        }
                        _ => name,
                    };
                    (Some(icon), name)
                }
                // What narrows a library: each row the way to its list, and says how it
                // is set.
                (Some(Pick::Filter), None) => {
                    let icon = [Icon::Close, Icon::Film, Icon::Clock, Icon::Eye].get(index);
                    match name.split_once(": ") {
                        Some((what, set)) => {
                            // As a word of its own it begins as one.
                            let mut letters = set.chars();
                            let set: String = letters
                                .next()
                                .into_iter()
                                .flat_map(char::to_uppercase)
                                .chain(letters)
                                .collect();
                            end.push(div().child(set).into_any_element());
                            end.push(Icon::Forth.sized(16., theme::TEXT_QUIET).into_any_element());
                            (icon.copied(), what.to_owned())
                        }
                        None => (icon.copied(), name),
                    }
                }
                // How the group plays, at the end of the rows that change it.
                (Some(Pick::Group), None) => {
                    let order = self.watching.as_ref().and_then(|watching| watching.order);
                    match (name.as_str(), order) {
                        (SHUFFLE_GROUP, Some((shuffled, _))) => {
                            end.push(parts::switch(shuffled).into_any_element());
                        }
                        (REPEAT_GROUP, Some((_, repeat))) => {
                            end.push(div().child(repeat_word(repeat)).into_any_element());
                        }
                        _ => {}
                    }
                    (None, name)
                }
                _ => (None, name),
            };
            // A tick by what is chosen now, where the list is of something chosen.
            if current == Some(index) {
                end.push(Icon::Check.sized(18., theme::VOLT).into_any_element());
            }
            let wrong = option == Some(Opt::SignOut);
            let row = parts::row(("choice-row", index), Some(index) == selected)
                .h(sized(CHOICE_ROW))
                .relative()
                .when(wrong, |row| row.text_color(rgb(theme::WRONG)))
                .children(icon.map(|icon| {
                    icon.sized(
                        20.,
                        if wrong {
                            theme::WRONG
                        } else {
                            theme::TEXT_SOFT
                        },
                    )
                }))
                .map(|row| {
                    if let Some(Opt::FromStart | Opt::PlayNext | Opt::PlayLast) = option {
                        // Of what, after it and cut short if it is long: what the row
                        // does stays whole.
                        let of = div().flex_1().min_w_0().truncate().child(card.clone());
                        row.child(div().flex_none().child(name))
                            .child(of.text_color(rgb(theme::TEXT_QUIET)))
                    } else {
                        row.child(div().flex_1().min_w_0().truncate().child(name))
                            .child(parts::row_end().children(end))
                    }
                })
                // Another part of the list begins here.
                .when(begins.contains(&index), |row| {
                    row.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(sized(12.))
                            .right(sized(12.))
                            .h(px(1.))
                            .bg(rgb(theme::LINE)),
                    )
                })
                .on_hover(cx.listener(move |this, over, window, cx| {
                    this.point_in_choice(index, *over && parts::selecting(window), cx);
                }))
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
            let inside = self.level().inside.min(items.saturating_sub(1));
            let holds = match cards.get(1).map(|item| item.kind) {
                Some(ItemKind::Season) => "Seasons",
                _ => "Episodes",
            };
            return [
                (String::new(), items.min(1)),
                (holds.to_owned(), inside),
                ("Cast and crew".to_owned(), people),
                (
                    "More like this".to_owned(),
                    items.saturating_sub(1 + inside + people),
                ),
            ]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .collect();
        }
        // What a search found, a kind to a section.
        if self.level().search.is_some() {
            let found = self.level().found.iter();
            return found.filter(|(_, count)| *count > 0).cloned().collect();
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

    /// Whether the cards here are in rows that go sideways, a section to a row: at home
    /// and on a page. Anywhere else they are a grid.
    /// The colour under everything: the ground's, with a little of the picture's that is
    /// across the window, which is of what the selection is on at home and of the item on
    /// its page. A blur's colour is known before the picture is.
    fn ground(&self) -> u32 {
        let level = self.level();
        let item = if self.at_home() {
            self.card_item(self.featured())
        } else if level.about.is_some() {
            level.items.first()
        } else {
            None
        };
        item.and_then(|item| item.backdrop_image.as_ref().or(item.primary_image.as_ref()))
            .and_then(|image| image.blurhash.as_deref())
            .and_then(images::blurhash::average)
            .map_or(theme::GROUND, |colour| theme::tinted(theme::GROUND, colour))
    }

    /// How much of a screen's top the bar is over: nothing where it is along the bottom.
    fn under_bar(&self) -> f32 {
        if self.narrow { 0. } else { BAR }
    }

    /// The card home's top is about: the one the selection is on, and the first where
    /// there is no selection to see. Under a finger the top stays what it is.
    fn featured(&self) -> usize {
        if self.selecting {
            self.level().selected
        } else {
            0
        }
    }

    fn in_rows(&self) -> bool {
        self.pictured() || self.level().search.is_some()
    }

    /// Whether the section of a page that begins with the card `first` is a list
    /// downward, not a row that goes sideways: its episodes, in a narrow window.
    fn lists(&self, first: usize) -> bool {
        let episodes = |item: &MediaItem| item.kind == ItemKind::Episode;
        self.narrow && self.level().about.is_some() && self.card_item(first).is_some_and(episodes)
    }

    /// Whether the card at `index` is in such a list.
    fn in_list(&self, index: usize) -> bool {
        self.place(index)
            .is_some_and(|(_, at)| self.lists(index - at))
    }

    /// Whether where the user is begins with a picture across the window, under the bar:
    /// home and a page.
    fn pictured(&self) -> bool {
        self.at_home() || self.level().about.is_some()
    }

    /// Which section the card at `index` is in, and where in it, both counted from none.
    fn place(&self, index: usize) -> Option<(usize, usize)> {
        let mut first = 0;
        for (section, (_, count)) in self.sections().iter().enumerate() {
            if index < first + count {
                return Some((section, index - first));
            }
            first += count;
        }
        None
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
        let search = self.level().search.clone();
        if let Some(item) = self.level().about.clone() {
            // What was kept of the server's last answer shows at once, where nothing of
            // the page shows yet (docs/decisions/0072).
            let nothing_yet = self.level().details.is_none();
            let kept = nothing_yet.then(|| connection.kept(Asked::about(&item)));
            let asking = connection.about(item);
            self.level_mut().loading = cx.spawn(async move |this, cx| {
                if let Some(kept) = kept
                    && let Some(about) = kept.await
                {
                    this.update(cx, |this, cx| this.show_about(depth, Ok(about), cx))
                        .ok();
                }
                let answer = asking.await;
                this.update(cx, |this, cx| this.show_about(depth, answer, cx))
                    .ok();
            });
            return;
        }
        if search.as_ref().is_some_and(|term| term.trim().is_empty()) {
            // Nothing to search for yet.
            let level = self.level_mut();
            (level.items, level.total, level.selected) = (Vec::new(), None, 0);
            level.found.clear();
            level.loading = Task::ready(());
            return cx.notify();
        }
        if let Some(term) = search {
            // What is called something like it, wherever it is: each kind asked for by
            // itself, to stand in a row of its own.
            self.level_mut().loading = cx.spawn(async move |this, cx| {
                let (mut items, mut found, mut total) = (Vec::new(), Vec::new(), 0);
                let mut problem = None;
                for (name, kind) in FOUND {
                    let query = ItemQuery {
                        recursive: true,
                        kinds: vec![kind],
                        search: Some(term.trim().to_owned()),
                        sort: Some(SortBy::Name),
                        limit: Some(FOUND_OF_EACH),
                        ..ItemQuery::default()
                    };
                    match connection.items(query).await {
                        Ok(page) => {
                            total += page.total;
                            found.push((name.to_owned(), page.items.len()));
                            items.extend(page.items);
                        }
                        Err(said) => {
                            problem = Some(said);
                            break;
                        }
                    }
                }
                this.update(cx, |this, cx| {
                    // The level this was asked for; it is dropped with its task otherwise.
                    let Some(level) = this.levels.get_mut(depth) else {
                        return;
                    };
                    match problem {
                        Some(problem) => level.problem = Some(problem),
                        None => {
                            (level.items, level.found) = (items, found);
                            (level.total, level.problem) = (Some(total), None);
                        }
                    }
                    this.keep_selection_in_range();
                    cx.notify();
                })
                .ok();
            });
            return;
        }
        if self.at_home() {
            let kept = self.shelves.is_empty();
            let kept = kept.then(|| connection.kept(Asked::home()));
            let asking = connection.home();
            self.home_loading = cx.spawn(async move |this, cx| {
                if let Some(kept) = kept
                    && let Some(shelves) = kept.await
                {
                    this.update(cx, |this, cx| this.show_home(shelves, cx)).ok();
                }
                match asking.await {
                    Ok(shelves) => {
                        this.update(cx, |this, cx| this.show_home(shelves, cx)).ok();
                    }
                    // Home still has its libraries.
                    Err(problem) => log::warn!("what to go on with could not be listed: {problem}"),
                }
            });
        }
        let first = self.query_of(self.level());
        // At home the server's folder for playlists is left out while nothing is in it:
        // asked together with the first of the libraries.
        let at_top = depth == 0;
        // Of a level that shows nothing yet, the first page as it was kept, at once.
        let kept = self.level().total.is_none().then(|| {
            let playlists = at_top.then(|| connection.kept(Asked::empty_playlists()));
            (connection.kept(Asked::listed(&first)), playlists)
        });
        let mut playlists = at_top.then(|| connection.empty_playlists());
        self.level_mut().loading = cx.spawn(async move |this, cx| {
            if let Some((page, playlists)) = kept
                && let Some(page) = page.await
            {
                let left_out = match playlists {
                    Some(kept) => kept.await.flatten(),
                    None => None,
                };
                this.update(cx, |this, cx| {
                    this.show_page(depth, &first, Ok(page), left_out.as_ref(), cx)
                })
                .ok();
            }
            let mut start = 0;
            let mut left_out = None;
            loop {
                let query = ItemQuery {
                    start,
                    ..first.clone()
                };
                // The first page is what the level starts with the next time: kept.
                let page = if start == 0 {
                    futures::future::Either::Left(connection.listed(query.clone()))
                } else {
                    futures::future::Either::Right(connection.items(query.clone()))
                };
                let page = match playlists.take() {
                    Some(asking) => {
                        let (page, empty) = futures::future::join(page, asking).await;
                        left_out = empty;
                        page
                    }
                    None => page.await,
                };
                let more = this.update(cx, |this, cx| {
                    this.show_page(depth, &query, page, left_out.as_ref(), cx)
                });
                // Also when the grid itself is gone.
                if !matches!(more, Ok(Some(true))) {
                    break;
                }
                start += PAGE;
            }
        });
    }

    /// What is asked of the server for the first page of `level`, as libraries are sorted
    /// and narrowed down now.
    fn query_of(&self, level: &Level) -> ItemQuery {
        let (sort, descending) = if level.sortable {
            self.order.query()
        } else {
            (SortBy::Name, false)
        };
        let only = if level.sortable {
            self.only
        } else {
            Only::Everything
        };
        let query = match &level.person {
            // What somebody had a part in, wherever it is.
            // ponytail: movies and series. An episode somebody was only a guest in is
            // left out; ask for episodes too once a library has such guests.
            Some(person) => ItemQuery {
                recursive: true,
                kinds: vec![ItemKind::Movie, ItemKind::Series],
                person: Some(person.clone()),
                ..ItemQuery::default()
            },
            // The genre and the year are set for libraries only.
            None => listing(level.parent.clone(), only, level.genre.clone(), level.year),
        };
        ItemQuery {
            // A playlist comes as it was put together, which is how the server lists it
            // when no order is asked for.
            sort: (!level.playlist).then_some(sort),
            descending,
            start: 0,
            limit: Some(PAGE),
            ..query
        }
    }

    /// Puts what the server said of an item on its page, the level at `depth`: the level
    /// it was asked for, which may be gone by now.
    fn show_about(
        &mut self,
        depth: usize,
        answer: Result<server::About, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(level) = self.levels.get_mut(depth) else {
            return;
        };
        match answer {
            Ok(about) => {
                level.inside = about.inside.len();
                level.next = about.next;
                level.within = about.within;
                level.items = page_cards(&about.details, about.inside, about.alike);
                level.total = Some(level.items.len());
                level.problem = None;
                level.details = Some(about.details);
            }
            Err(problem) => level.problem = Some(problem),
        }
        self.keep_selection_in_range();
        cx.notify();
    }

    /// Puts home's rows where they are shown, the selection staying on its card.
    fn show_home(&mut self, shelves: Shelves, cx: &mut Context<Self>) {
        self.keeping_selection(|this| this.shelves = shelves);
        self.ask_about_selected(cx);
        cx.notify();
    }

    /// Puts a page of what the level at `depth` has into it: the level it was asked for,
    /// which may be gone by now. `asked` is what the server was asked for the page;
    /// `left_out` is not shown. Says whether more pages follow, and nothing where this
    /// one did not come.
    fn show_page(
        &mut self,
        depth: usize,
        asked: &ItemQuery,
        page: Result<Page<MediaItem>, String>,
        left_out: Option<&ItemId>,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let level = self.levels.get_mut(depth)?;
        cx.notify();
        let more = match page {
            Ok(page) => {
                if asked.start == 0 {
                    (level.problem, level.placed) = (None, 0);
                    // Asked another way than what is shown was, none of that stays.
                    // Asked the same way again it does, each card until what is new comes
                    // for its place: a level somebody is deep in does not shrink under them.
                    if level.listed.as_ref() != Some(asked) {
                        level.items.clear();
                        level.listed = Some(asked.clone());
                    }
                }
                let got = page.items.len();
                let shown = |item: &MediaItem| Some(&item.id) != left_out;
                let fresh = page.items.into_iter().filter(shown).collect();
                place(&mut level.items, &mut level.placed, fresh);
                let hidden = asked.start + got - level.placed;
                let total = page.total.saturating_sub(hidden);
                level.total = Some(total);
                let more = got > 0 && level.placed < total;
                if !more {
                    // What the server no longer has goes with the last page.
                    level.items.truncate(level.placed);
                }
                // The selected card of a level that has just come may be picked next.
                if asked.start == 0 && depth + 1 == self.levels.len() {
                    self.resting = self.ask_ahead(self.level().selected, cx);
                }
                Some(more)
            }
            Err(problem) => {
                level.problem = Some(problem);
                None
            }
        };
        self.keep_selection_in_range();
        more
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
        // Where the keys are, while they are not on a card: on the bar, or on a button of
        // a page that is not its first.
        let bar = self.on_bar.map(|on| format!(" bar={}", on.name()));
        let act = Some(self.lit_act()).filter(|act| *act != Act::Go);
        let keys = bar.or_else(|| act.map(|act| format!(" button={act:?}")));
        let search = format!("{search}{}", keys.unwrap_or_default());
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
        let together = self.watching.as_ref().map_or_else(String::new, |watching| {
            let apart = if watching.apart { " apart" } else { "" };
            format!(
                " together={:?} members={}{apart}",
                watching.name,
                watching.members.len()
            )
        });
        let page = level.details.as_ref().map_or_else(String::new, |details| {
            format!(
                " page={:?} credits={:?} buttons={:?}",
                facts(details),
                credits(&details.people),
                level.items.first().map_or_else(Vec::new, |item| {
                    let acts = page_acts(item, level.next.as_ref());
                    acts.into_iter().map(|(_, says)| says).collect()
                })
            )
        });
        println!(
            "check: screen=browse at={:?}{search}{order}{page}{together} items={} sections={sections:?} pictures={pictures} selected={selected:?} problem={problem:?} user={:?}",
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
        self.on_bar = None;
        let level = self.level_mut();
        (level.selected, level.moved, level.act) = (selected, true, Act::Go);
        if self.in_rows() {
            // A picture with words across the top, and under it a row to a section: the
            // row with the selected card comes into view, and the card within its row. At
            // home the first row shows together with the picture; on a page the picture
            // is the first section, the page's own.
            let section = self.place(selected).map_or(0, |(section, _)| section);
            if self.at_home() {
                let child = if section == 0 { 0 } else { section + 1 };
                self.home_scroll.scroll_to_item(child);
            } else if !self.in_list(selected) {
                // A list is higher than the window: its row is brought into view as
                // the selection is, in `reveal_selected`.
                self.level().page_scroll.scroll_to_item(section);
            }
            self.reveal = true;
            self.ask_about_selected(cx);
        } else {
            self.level()
                .scroll
                .scroll_to_item(selected / columns, ScrollStrategy::Nearest);
        }
        self.resting = self.ask_ahead(selected, cx);
        cx.notify();
    }

    /// Moves the selection one card left or right, staying where it is at either end.
    fn sideways(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(choice) = &self.choice {
            // A question's answers are side by side; a list has no left and no right.
            if choice.of.asks() {
                self.choice_move(by > 0, cx);
            }
            return;
        }
        // Along the bar, and no further than its ends.
        if let Some(on) = self.on_bar {
            let items = self.bar_items();
            let at = items.iter().position(|item| *item == on).unwrap_or(0);
            let to = at
                .saturating_add_signed(by)
                .min(items.len().saturating_sub(1));
            self.on_bar = items.get(to).copied();
            return cx.notify();
        }
        // And along a page's buttons, from its own card.
        let acts = self.acts();
        if let Some(at) = acts.iter().position(|act| *act == self.lit_act()) {
            let to = at.saturating_add_signed(by).min(acts.len() - 1);
            self.level_mut().act = acts[to];
            return cx.notify();
        }
        let selected = self.level().selected;
        // A list has no left and no right.
        if self.in_list(selected) {
            return;
        }
        let target = selected.saturating_add_signed(by);
        // A row that goes sideways ends where its section does.
        let section = |index| self.place(index).map(|(section, _)| section);
        let same_row = !self.in_rows() || section(target) == section(selected);
        if target < self.card_count() && same_row {
            self.select(target, cx);
        }
    }

    /// Moves the selection a row up or down, staying where it is at the edge.
    fn updown(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.choice.is_some() {
            return self.choice_move(down, cx);
        }
        // From the bar there is only down, to where the keys were; and from one along
        // the bottom, which is come to past either end of the rows, either way.
        if self.on_bar.is_some() {
            if down || self.narrow {
                self.on_bar = None;
                cx.notify();
            }
            return;
        }
        // Out of the search's field: up is the bar, down what was found.
        if !down && self.level().search.is_some() && self.in_box {
            return self.onto_bar(cx);
        }
        if self.leave_field(cx) {
            return;
        }
        // A row that goes sideways has all of its section, and a list one card to a row.
        let in_rows = self.in_rows();
        let mut first = 0;
        let sections: Vec<(usize, usize)> = self
            .sections()
            .iter()
            .map(|(_, count)| {
                let columns = match (in_rows, self.lists(first)) {
                    (false, _) => self.columns,
                    (true, true) => 1,
                    (true, false) => usize::MAX,
                };
                first += count;
                (*count, columns)
            })
            .collect();
        let rows = rows_by(&sections);
        match vertical(&rows, self.level().selected, down) {
            Some(target) => self.select(target, cx),
            // Up from the first row of what was found is the field again.
            None if !down && self.level().search.is_some() => {
                self.in_box = true;
                cx.notify();
            }
            // Past a page's last row is what it says at its foot, which no card stands
            // in; and up from its first, its top again.
            None if self.level().about.is_some() => {
                let scroll = &self.level().page_scroll;
                if down {
                    scroll.scroll_to_bottom();
                } else if scroll.offset().y < px(0.) {
                    scroll.scroll_to_item(0);
                } else {
                    // At its top already: the bar is what is above.
                    return self.onto_bar(cx);
                }
                self.reveal = true;
                cx.notify();
            }
            // Above the first row is the bar, and under the last, one along the bottom.
            None if !down || self.narrow => self.onto_bar(cx),
            None => {}
        }
    }

    /// The library the user is in, as the bar shows it. A page is in the library that
    /// holds its item, wherever it was come to from; anything else is in the library that
    /// was gone into.
    fn here(&self) -> Option<&ItemId> {
        let libraries = &self.levels[0].items;
        let holds = |above: &&ItemId| libraries.iter().any(|library| library.id == **above);
        let gone_into = self.levels.get(1).and_then(|level| level.parent.as_ref());
        self.level().within.iter().find(holds).or(gone_into)
    }

    /// What the keys can be on in the bar, from left to right: the places by their names,
    /// then the signs, which a search has none of. Along the bottom, what that bar has.
    fn bar_items(&self) -> Vec<BarItem> {
        if self.narrow {
            let group = self.watching.as_ref().map(|_| BarItem::Together);
            let begins = [BarItem::Home, BarItem::Libraries, BarItem::Search];
            return begins
                .into_iter()
                .chain(group)
                .chain([BarItem::More])
                .collect();
        }
        let mut items = vec![BarItem::Home];
        items.extend((0..self.levels[0].items.len()).map(BarItem::Library));
        if self.level().search.is_none() {
            items.extend(self.watching.as_ref().map(|_| BarItem::Together));
            items.extend([BarItem::Search, BarItem::More]);
        }
        items
    }

    /// Where the user is, as the bar names it.
    fn bar_place(&self) -> Option<BarItem> {
        if self.at_home() {
            return Some(BarItem::Home);
        }
        if self.narrow && self.level().search.is_some() {
            return Some(BarItem::Search);
        }
        let libraries = &self.levels[0].items;
        let at = self
            .here()
            .and_then(|here| libraries.iter().position(|library| library.id == *here));
        // Along the bottom the libraries are one thing.
        at.map(|at| {
            if self.narrow {
                BarItem::Libraries
            } else {
                BarItem::Library(at)
            }
        })
    }

    /// Brings into view, in a bar that has no room for all its places, the one the keys
    /// are on or else the one the user is at: once for each, so that the line stays where
    /// a finger drew it.
    fn reveal_place(&mut self) {
        let place = match self.on_bar.or_else(|| self.bar_place()) {
            Some(BarItem::Home) => Some(0),
            Some(BarItem::Library(at)) => Some(at + 1),
            _ => None,
        };
        if place != std::mem::replace(&mut self.place_shown, place)
            && let Some(place) = place
        {
            self.places_scroll.scroll_to_item(place);
        }
    }

    /// Puts the keys on the bar: on where the user is, if that is named there.
    fn onto_bar(&mut self, cx: &mut Context<Self>) {
        let items = self.bar_items();
        let here = self.bar_place();
        let here = here.filter(|here| items.contains(here));
        self.on_bar = here.or_else(|| items.first().copied());
        cx.notify();
    }

    /// Does what a click on the thing in the bar the keys are on does.
    fn bar_pick(&mut self, cx: &mut Context<Self>) {
        match self.on_bar.take() {
            // Already there, it is home's top that is gone to.
            Some(BarItem::Home) if self.at_home() => {
                self.home_scroll.set_offset(gpui::Point::default());
            }
            Some(BarItem::Home) => self.back_to(0, cx),
            // Along the bottom the search is a place, not a way further in: come to from
            // home, and there once.
            Some(BarItem::Search) if self.narrow => {
                if self.level().search.is_none() {
                    self.back_to(0, cx);
                }
                self.search(cx);
            }
            Some(BarItem::Library(at)) => self.go_to_library(at, cx),
            Some(BarItem::Libraries) => self.choose(Pick::Libraries, cx),
            Some(BarItem::Together) => self.choose(Pick::Group, cx),
            Some(BarItem::Search) => self.search(cx),
            Some(BarItem::More) => self.more(cx),
            None => {}
        }
        cx.notify();
    }

    /// The pointer came over something in the bar: while the keys are on the bar, they
    /// are on what the pointer is on.
    fn point_at_bar(&mut self, item: BarItem, over: bool, cx: &mut Context<Self>) {
        if over && self.on_bar.is_some_and(|on| on != item) {
            self.on_bar = Some(item);
            cx.notify();
        }
    }

    /// The buttons of the page the user is on, while the selection is on the page's own
    /// card: what left and right go along. None anywhere else.
    fn acts(&self) -> Vec<Act> {
        let level = self.level();
        let own = level.about.is_some() && level.selected == 0 && self.on_bar.is_none();
        let item = level.items.first().filter(|_| own);
        item.map_or_else(Vec::new, |item| {
            let acts = page_acts(item, level.next.as_ref());
            acts.into_iter().map(|(act, _)| act).collect()
        })
    }

    /// Which of those the keys are on: the first, where the one they were on is gone.
    fn lit_act(&self) -> Act {
        let acts = self.acts();
        let kept = acts.contains(&self.level().act);
        let first = acts.first().copied().unwrap_or(Act::Go);
        if kept { self.level().act } else { first }
    }

    /// Does what a page's button does.
    fn page_act(&mut self, act: Act, cx: &mut Context<Self>) {
        match act {
            Act::Go => self.open(0, false, cx),
            Act::FromStart => self.open(0, true, cx),
            Act::Watched | Act::Favourite => {
                // The page's own item, wherever the selection is.
                self.level_mut().selected = 0;
                let mark = if act == Act::Watched {
                    Mark::Watched
                } else {
                    Mark::Favourite
                };
                self.toggle(mark, cx);
            }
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

    /// Whether picking the card at `index` plays it: where the row is about going on with
    /// something. That is home's first two rows, a season's episodes on its page, a page's
    /// own card, and a playlist. Anywhere else a card opens its page.
    fn plays_at_once(&self, index: usize) -> bool {
        let level = self.level();
        let Some(item) = self.card_item(index) else {
            return false;
        };
        let on_page = level.about.is_some().then(|| {
            index == 0 || item.kind == ItemKind::Episode && (1..=level.inside).contains(&index)
        });
        // Only home's rows have names that say so.
        let row = self
            .at_home()
            .then(|| self.place(index))
            .flatten()
            .and_then(|(section, _)| self.sections().into_iter().nth(section))
            .map(|(name, _)| name);
        plays_when_picked(item, on_page, level.playlist, row.as_deref())
    }

    /// Plays the card at `index` from where the user left off in it, whatever picking the
    /// card would do.
    fn play(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.card_item(index).cloned() {
            self.play_picked(item, false, cx);
        }
    }

    /// Does what picking the card at `index` does: goes into a library, plays where the
    /// row is about going on, and opens the item's page anywhere else.
    ///
    /// What plays goes on from where the user left off in it; `from_start` plays it from
    /// its beginning, wherever the card is.
    fn open(&mut self, index: usize, from_start: bool, cx: &mut Context<Self>) {
        let Some(item) = self.card_item(index).cloned() else {
            return;
        };
        // A list left open does not come along, nor the board of keys; and back from what
        // is opened, the keys are on its card.
        (self.choice, self.keyboard, self.in_box) = (None, None, false);
        let at_once = self.plays_at_once(index);
        let level = self.level_mut();
        (level.selected, level.moved) = (index, true);
        // A series' own card on its page goes on where the user stands in the series.
        let next = level
            .next
            .clone()
            .filter(|_| index == 0 && level.about.is_some());
        let plays = !item.is_folder && item.playable == Some(MediaKind::Video);
        if let Some(next) = next {
            self.play_picked(next, from_start, cx);
        } else if item.kind == ItemKind::Person {
            let mut level = Level::new(item.name, None);
            level.person = Some(item.id);
            self.levels.push(level);
            self.reload(cx);
            cx.notify();
        } else if item.is_folder && !matches!(item.kind, ItemKind::Series | ItemKind::Season) {
            self.enter(item, cx);
        } else if plays && (at_once || from_start) {
            self.play_picked(item, from_start, cx);
        } else {
            self.about(index, cx);
        }
    }

    /// The level that `folder` is when gone into.
    fn level_of(&self, folder: &MediaItem) -> Level {
        let narrowed = self.narrowed.get(&folder.id).cloned().unwrap_or_default();
        let mut level = Level::new(folder.name.clone(), Some(folder.id.clone()));
        level.sortable = folder.kind == ItemKind::Folder;
        // A library comes back narrowed down as it was left.
        if level.sortable {
            (level.genre, level.year) = narrowed;
        }
        level.playlist = folder.kind == ItemKind::Playlist;
        level
    }

    /// What picking the card at `index` would have the server asked for, as [`Self::open`]
    /// has it. Nothing where the card plays, or leads nowhere.
    fn ahead_of(&self, index: usize) -> Option<Ahead> {
        let item = self.card_item(index)?;
        // A page's own card plays what the page is about.
        if self.level().about.as_ref() == Some(&item.id) {
            return None;
        }
        let plays = !item.is_folder && item.playable == Some(MediaKind::Video);
        if item.kind == ItemKind::Person {
            let mut level = Level::new(item.name.clone(), None);
            level.person = Some(item.id.clone());
            Some(Ahead::Page(self.query_of(&level)))
        } else if item.is_folder && !matches!(item.kind, ItemKind::Series | ItemKind::Season) {
            Some(Ahead::Page(self.query_of(&self.level_of(item))))
        } else if plays && self.plays_at_once(index) {
            None
        } else {
            Some(Ahead::About(item.id.clone()))
        }
    }

    /// The selection or the pointer has come to the card at `index`. Once it has rested
    /// there, the server is asked for what picking the card would show, and the answer
    /// kept: whoever picks it then has it at once (docs/decisions/0072). Dropping what
    /// comes back takes the wait back.
    fn ask_ahead(&mut self, index: usize, cx: &mut Context<Self>) -> Task<()> {
        let Some(ahead) = self.ahead_of(index) else {
            return Task::ready(());
        };
        let connection = self.connection.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            // Whoever opens it asks again, and says what would not come.
            match ahead {
                Ahead::Page(query) => {
                    if !connection.asked_lately(&Asked::listed(&query)) {
                        connection.listed(query).await.ok();
                    }
                }
                Ahead::About(item) => {
                    if connection.asked_lately(&Asked::about(&item)) {
                        return;
                    }
                    let Ok(about) = connection.about(item).await else {
                        return;
                    };
                    // And the picture across its page.
                    this.update(cx, |this, cx| {
                        if let Some((image, kind)) = picture_of(&about.details.item, WIDE) {
                            let points = (this.width / 320.).ceil() * 320.;
                            this.want_at(image.clone(), kind, points, true, this.dots, cx);
                        }
                    })
                    .ok();
                }
            }
        })
    }

    /// The pointer came over the card at `index`, or left it. The selection is where the
    /// pointer is, so that one card is lit and not two; nothing is brought into view for
    /// it, which would move the cards under the pointer.
    fn point_at(&mut self, index: usize, over: bool, cx: &mut Context<Self>) {
        if over {
            self.pointing = (index, self.ask_ahead(index, cx));
            // Not under a list or a question, which has the selection while it is there.
            let elsewhere = self.level().selected != index || self.on_bar.is_some();
            if self.choice.is_none() && elsewhere {
                self.on_bar = None;
                let level = self.level_mut();
                (level.selected, level.moved, level.act) = (index, true, Act::Go);
                self.ask_about_selected(cx);
                cx.notify();
            }
        } else if self.pointing.0 == index {
            // Not the card it went on to, which may have said so first.
            self.pointing.1 = Task::ready(());
        }
    }

    /// The pointer came over the row at `index` of a list, or over that answer to a
    /// question: the selection is where the pointer is.
    fn point_in_choice(&mut self, index: usize, over: bool, cx: &mut Context<Self>) {
        if let Some(choice) = self
            .choice
            .as_mut()
            .filter(|choice| over && choice.selected != index)
        {
            choice.selected = index;
            cx.notify();
        }
    }

    /// Goes into `folder`: a level of its own under where the user is.
    fn enter(&mut self, folder: MediaItem, cx: &mut Context<Self>) {
        let level = self.level_of(&folder);
        self.levels.push(level);
        self.reload(cx);
        cx.notify();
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
        // Already searching: the keys go to its field, and there is no search in a search.
        if self.level().search.is_some() {
            self.in_box = true;
            return cx.notify();
        }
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

    /// Empties what is searched for, and the keys are the field's to type anew.
    fn search_clear(&mut self, cx: &mut Context<Self>) {
        self.search_field
            .update(cx, |field, cx| field.set_text("", cx));
        if let Some(term) = &mut self.level_mut().search {
            term.clear();
        }
        self.in_box = true;
        self.reload(cx);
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

    /// Asks the server for the rest of what home's top says of the card the selection is
    /// on, once it has rested there.
    fn ask_about_selected(&mut self, cx: &mut Context<Self>) {
        // Replacing the task drops the wait that was running.
        self.asking_about = Task::ready(());
        let card = self.card_item(self.level().selected);
        let Some(card) = card.filter(|_| self.at_home()) else {
            return;
        };
        if matches!(card.kind, ItemKind::Folder | ItemKind::Person)
            || self.known.contains_key(&card.id)
        {
            return;
        }
        let (item, connection) = (card.id.clone(), self.connection.clone());
        self.asking_about = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HERO_PAUSE).await;
            match connection.details(item.clone()).await {
                Ok(details) => {
                    this.update(cx, |this, cx| {
                        this.known.insert(item, details);
                        cx.notify();
                    })
                    .ok();
                }
                // The top says what the card knew.
                Err(problem) => log::warn!("an item could not be asked about: {problem}"),
            }
        });
    }

    /// The server says that what it has is no longer what it was, or what the user has
    /// seen of it (docs/decisions/0072). What is shown is asked for again once that word
    /// has stopped coming: it comes in bursts.
    pub(crate) fn changed(&mut self, cx: &mut Context<Self>) {
        // Replacing the task drops the wait that was running.
        self.hearing = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CHANGE_PAUSE).await;
            this.update(cx, |this, cx| this.reload(cx)).ok();
        });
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

    /// How many steps in from home the user is: a level for each, and one for a list that
    /// is open. What a browser's own way back counts (docs/decisions/0089).
    pub(crate) fn depth(&self) -> usize {
        self.levels.len() - 1 + usize::from(self.choice.is_some())
    }

    /// Back up one level. From home there is none: an app the page is shown in is told.
    fn back(&mut self, cx: &mut Context<Self>) {
        // A list that is open goes first, then the keys from the bar to where they were.
        if self.choice.take().is_some() || self.on_bar.take().is_some() {
            return cx.notify();
        }
        if self.levels.len() > 1 {
            self.levels.pop();
            self.keyboard = None;
            // What was watched down there may show up here.
            self.reload(cx);
            cx.notify();
        } else {
            platform::leave();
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
        wider: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<PictureKey> {
        let (image, kind) = picture_of(self.card_item(index)?, shape)?;
        let image = image.clone();
        // By quarters of how much wider the cards are drawn: a window dragged wider does
        // not ask for every width on the way.
        let wider = (wider * 4.).ceil() / 4.;
        self.want(image, kind, shape.width * wider, false, window, cx)
    }

    /// The same for `image`, a picture of the `kind`, drawn `points` wide. `big` is the
    /// one across the window: another picture than a card's of the same thing.
    fn want(
        &mut self,
        image: ItemImage,
        kind: ImageKind,
        points: f32,
        big: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<PictureKey> {
        self.dots = window.scale_factor() * size::times(window);
        self.want_at(image, kind, points, big, self.dots, cx)
    }

    /// The same where there is no window to ask how many pixels a length is: `dots` says.
    fn want_at(
        &mut self,
        image: ItemImage,
        kind: ImageKind,
        points: f32,
        big: bool,
        dots: f32,
        cx: &mut Context<Self>,
    ) -> Option<PictureKey> {
        self.shown += 1;
        let key = (image.item.clone(), kind, image.tag.clone(), big);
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
        // No wider than a server keeps pictures worth having.
        let width = ((points * dots).ceil() as u32).min(1920);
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

    /// A card: an item's picture with its marks on it, and under that its name. `wider` is
    /// how many times as big as its shape it is drawn.
    fn card(
        &mut self,
        index: usize,
        shape: Shape,
        wider: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        self.card_as(index, shape, wider, false, window, cx)
    }

    /// A card, its words under its picture, or `beside` it in a list downward: there it
    /// is as wide as the list, and says how long it is and what it is about as well.
    fn card_as(
        &mut self,
        index: usize,
        shape: Shape,
        wider: f32,
        beside: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let picture = self
            .want_picture(index, shape, wider, window, cx)
            .and_then(|key| self.pictures.get(&key));
        let blur = picture.and_then(|picture| picture.blur.clone());
        let loaded = picture.and_then(|picture| picture.loaded.clone());
        let item = self.card_item(index)?;
        let pictureless = picture.is_none();
        // While the keys are in the search's field, no card has them.
        let in_box = self.level().search.is_some() && self.in_box && self.keyboard.is_none();
        let selected =
            index == self.level().selected && !in_box && self.on_bar.is_none() && self.selecting;
        let (progress, played) = (progress(item), item.user_data.played);
        let favourite = item.user_data.favorite;
        // For a list: how long it is, and what it is about. Somebody's is their part.
        let runtime = item.runtime;
        let plot = item
            .overview
            .clone()
            .filter(|_| item.kind != ItemKind::Person);
        // Away from its season, an episode says which series it is of.
        let level = self.level();
        // On its season's page it is in its season.
        let in_season = level.about.is_some() && (1..=level.inside).contains(&index);
        let away = !in_season
            && (self.at_home()
                || level.search.is_some()
                || level.about.is_some()
                || level.playlist);
        // Its name, and under it what else a card says: which episode, whose part, or
        // the year.
        let said = label(item, away);
        let (name, under) = match said.split_once('\n') {
            Some((name, under)) => (name.to_owned(), Some(under.to_owned())),
            // A poster is too narrow to cut a name short for the sake of a year.
            None => {
                let year = item.production_year.filter(|_| shape == WIDE);
                (said, year.map(|year| year.to_string()))
            }
        };
        // What a click plays gets a way to its page for a pointer; a click alone opens the
        // page of the rest.
        let has_page = self.plays_at_once(index) && !(level.about.is_some() && index == 0);
        // What stands for a picture there is none of.
        let stand_in = match item.kind {
            ItemKind::Person => Icon::User,
            ItemKind::Folder => Icon::Folder,
            _ => Icon::Film,
        };
        // A face is round: its corners are half of it.
        let round = shape == FACE;
        let radius = if round {
            shape.width * wider / 2.
        } else {
            CORNER
        };
        let corner = sized(radius);
        let picture = div()
            .relative()
            .w_full()
            .h(sized(shape.height * wider))
            .rounded(corner)
            .bg(rgb(theme::RAISED))
            // The picture covers the blur once it is there.
            .children(blur.filter(|_| loaded.is_none()).map(|blur| {
                img(blur)
                    .absolute()
                    .size_full()
                    .rounded(corner)
                    .object_fit(ObjectFit::Fill)
            }))
            .children(loaded.map(|loaded| {
                img(loaded)
                    .absolute()
                    .size_full()
                    .rounded(corner)
                    .object_fit(ObjectFit::Cover)
            }))
            // Nothing to show, and nothing on its way: a sign of what kind of thing it is.
            .when(pictureless, |picture| {
                picture.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        // Somebody without a picture has the face their name makes:
                        // a row of people is not a row of empty cards.
                        .child(if round {
                            // All of the circle is the face.
                            parts::round_face(&item.name, shape.width * wider).into_any_element()
                        } else if item.kind == ItemKind::Person {
                            parts::face(&item.name, 72.).into_any_element()
                        } else {
                            stand_in.sized(28., theme::TEXT_QUIET).into_any_element()
                        }),
                )
            })
            // A favourite in one corner, and what was seen to the end in the other.
            .when(favourite || played, |picture| {
                let heart = favourite.then(|| {
                    div()
                        .size(sized(22.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgba(theme::SHADE))
                        .child(Icon::Heart.sized(13., theme::HEART))
                });
                picture.child(
                    div()
                        .absolute()
                        .top(sized(8.))
                        .left(sized(8.))
                        .right(sized(8.))
                        .flex()
                        .items_start()
                        .justify_between()
                        .child(div().children(heart))
                        .children(played.then(parts::seen)),
                )
            })
            // Left in the middle: how far, along the bottom.
            .children(progress.map(|progress| {
                div()
                    .absolute()
                    .left(sized(8.))
                    .right(sized(8.))
                    .bottom(sized(8.))
                    .child(parts::progress(progress))
            }))
            // The way to its page: on the card the keys are on, and on the one under the
            // pointer.
            .when(has_page, |picture| {
                picture.child(
                    div()
                        .id(("about", index))
                        .debug_selector(|| format!("about-{index}"))
                        .absolute()
                        .right(sized(8.))
                        .bottom(sized(if progress.is_some() { 20. } else { 8. }))
                        .size(sized(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgba(theme::SHADE))
                        .when(!selected, |mark| {
                            mark.invisible()
                                .group_hover("card", |style| style.visible())
                        })
                        .hover(|style| style.bg(rgb(theme::LIT)))
                        .active(|style| style.bg(rgb(theme::PRESSED)))
                        .child(Icon::About.sized(16., theme::WHITE))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // Not for the card as well, which would play it.
                            cx.stop_propagation();
                            this.about(index, cx);
                        })),
                )
            })
            // The card under the pointer shows that it is, and that it is pressed; the one
            // the keys are on has the line around it.
            .map(|picture| {
                if selected && self.choice.is_none() {
                    picture.child(parts::ring(radius))
                } else {
                    picture.child(
                        div()
                            .id(("under-pointer", index))
                            .absolute()
                            .inset_0()
                            .rounded(corner)
                            .border(sized(2.))
                            .border_color(gpui::transparent_black())
                            .group_hover("card", |style| {
                                style.border_color(rgb(theme::LINE_STRONG))
                            })
                            .group_active("card", |style| style.border_color(rgb(theme::WHITE))),
                    )
                }
            });
        let lone = under.is_none();
        let card = div()
            .id(("card", index))
            .debug_selector(|| format!("card-{index}"))
            .group("card")
            .cursor_pointer()
            .on_hover(cx.listener(move |this, over, window, cx| {
                this.point_at(index, *over && parts::selecting(window), cx);
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.open(index, false, cx)))
            // The other button asks what it is.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.about(index, cx)),
            );
        if beside {
            let quiet = rgb(theme::TEXT_QUIET);
            // How long it is, then what a card says under its name.
            let line: Vec<String> = [runtime.map(length), under].into_iter().flatten().collect();
            let words = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(sized(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(sized(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .children((!line.is_empty()).then(|| {
                    div()
                        .truncate()
                        .text_size(sized(13.))
                        .text_color(quiet)
                        .child(line.join("  ·  "))
                }))
                .children(plot.map(|plot| {
                    div()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_size(sized(13.))
                        .line_height(sized(18.))
                        .text_color(quiet)
                        .child(plot)
                }));
            return Some(
                // As wide as what is between the window's edges, however long what it
                // says: a row of a list that is drawn row by row has no width to go by.
                card.flex_none()
                    .w(sized(self.width - 2. * edge(self.width)))
                    .flex()
                    .items_center()
                    .gap(sized(12.))
                    .child(
                        div()
                            .flex_none()
                            .w(sized(shape.width * wider))
                            .child(picture),
                    )
                    .child(words),
            );
        }
        let card = card
            .flex_none()
            .w(sized(shape.width * wider))
            .flex()
            .flex_col()
            .gap(sized(6.))
            .child(picture)
            .child(
                div()
                    .h(sized(NAME_HEIGHT))
                    .px(sized(2.))
                    .overflow_hidden()
                    .line_height(sized(NAME_LINE))
                    // Under a face, in its middle.
                    .when(round, |words| words.text_center())
                    .child(
                        div()
                            .text_size(sized(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if selected {
                                theme::TEXT
                            } else {
                                theme::TEXT_SOFT
                            }))
                            // A name alone may take both lines.
                            .map(|name| {
                                if lone {
                                    name.line_clamp(2).text_ellipsis()
                                } else {
                                    name.truncate()
                                }
                            })
                            .child(name),
                    )
                    .children(under.map(|under| {
                        div()
                            .truncate()
                            .text_size(sized(13.))
                            .text_color(rgb(theme::TEXT_QUIET))
                            .child(under)
                    })),
            );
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
        let edge = edge(self.width);
        let count = self.card_count();
        // In a narrow window the wide ones are a list: a playlist's.
        let listed = shape.listed(self.width);
        let high = if listed {
            LIST_ROW
        } else {
            shape.row_height(wider)
        };
        let rows = rows
            .map(|row| {
                let cards = (row * columns..count.min((row + 1) * columns))
                    .filter_map(|index| self.card_as(index, shape, wider, listed, window, cx));
                div()
                    .h(sized(high))
                    .px(sized(edge))
                    // Room over the cards for the line around the one the keys are on.
                    .pt(sized(GAP / 2.))
                    .flex()
                    .gap(sized(GAP))
                    .children(cards.collect::<Vec<_>>())
            })
            .collect();
        self.forget_old_pictures(window, cx);
        rows
    }

    /// A section as a list downward under its name: a card to a row, its picture small
    /// at the left and what is said of it beside (docs/decisions/0089). A season's
    /// episodes in a narrow window, where a row that goes sideways shows two at a time
    /// and their names alone.
    fn listing(
        &mut self,
        section: usize,
        name: String,
        cards: Range<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // Where its rows are, for the keys to bring one into view: it goes nowhere itself.
        let scroll = self
            .level_mut()
            .rows
            .entry(name.clone())
            .or_default()
            .clone();
        scroll.set_offset(gpui::Point::default());
        let wider = LIST_PICTURE / WIDE.width;
        let rows: Vec<_> = cards
            .filter_map(|index| self.card_as(index, WIDE, wider, true, window, cx))
            .collect();
        div()
            .flex_none()
            .pb(sized(ROWS_APART))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(sized(40.))
                    .px(sized(edge(self.width)))
                    .flex()
                    .items_center()
                    .text_size(sized(18.))
                    .font_weight(FontWeight::BOLD)
                    .child(name),
            )
            .child(
                div()
                    .id(("list", section))
                    .debug_selector(move || format!("list-{section}"))
                    .px(sized(edge(self.width)))
                    .py(sized(8.))
                    .flex()
                    .flex_col()
                    .gap(sized(GAP))
                    .track_scroll(&scroll)
                    .children(rows),
            )
    }

    /// A section as a row that goes sideways under its name: at home, and on a page. Its
    /// `cards` are drawn `wider` times their `shape`.
    #[allow(clippy::too_many_arguments)]
    fn shelf(
        &mut self,
        section: usize,
        name: String,
        cards: Range<usize>,
        shape: Shape,
        wider: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let scroll = self
            .level_mut()
            .rows
            .entry(name.clone())
            .or_default()
            .clone();
        // With more cards than show at once, something to click that brings the rest: a
        // pointer's wheel goes up and down only. A finger draws the row along.
        let fit = (((self.width - 2. * edge(self.width) + GAP) / (shape.width * wider + GAP))
            .floor() as isize)
            .max(1);
        let along = (cards.len() as isize > fit && !platform::by_finger()).then(|| {
            let sign = |id: &'static str, icon: Icon, by: isize| {
                let cards = cards.clone();
                parts::sign((id, section), icon, 32.).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.row_along(cards.clone(), by, cx);
                    },
                ))
            };
            div()
                .flex()
                .gap(sized(4.))
                .child(sign("row-back", Icon::Back, -fit))
                .child(sign("row-forth", Icon::Forth, fit))
        });
        let tiles: Vec<_> = cards
            .filter_map(|index| self.card(index, shape, wider, window, cx))
            .collect();
        div()
            .flex_none()
            .pb(sized(ROWS_APART))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(sized(40.))
                    .px(sized(edge(self.width)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(sized(18.))
                            .font_weight(FontWeight::BOLD)
                            .child(name),
                    )
                    .children(along),
            )
            .child(
                div()
                    .id(("row", section))
                    .flex()
                    .gap(sized(GAP))
                    .px(sized(edge(self.width)))
                    // Room for the line around the card the keys are on.
                    .py(sized(8.))
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&scroll)
                    .children(tiles),
            )
    }

    /// Goes `by` cards along the row that has `cards`, from the selection if it is in that
    /// row and from the row's beginning if not.
    fn row_along(&mut self, cards: Range<usize>, by: isize, cx: &mut Context<Self>) {
        let selected = self.level().selected;
        let from = if cards.contains(&selected) {
            selected
        } else {
            cards.start
        };
        let last = cards.end.saturating_sub(1);
        self.select(from.saturating_add_signed(by).clamp(cards.start, last), cx);
    }

    /// Brings the card the selection went to into view within its row, as far from the
    /// window's edge as a row begins. The row says where its cards are once it was drawn.
    fn reveal_selected(&mut self, window: &Window) {
        if !std::mem::take(&mut self.reveal) {
            return;
        }
        let Some((section, column)) = self.place(self.level().selected) else {
            return;
        };
        let Some((name, _)) = self.sections().into_iter().nth(section) else {
            return;
        };
        let Some(row) = self.level().rows.get(&name) else {
            return;
        };
        let Some(card) = row.bounds_for_item(column) else {
            return;
        };
        // In a list it is the page that goes: up or down as far as brings the row whole
        // into view, clear of the band the page's way back stands in.
        if self.in_list(self.level().selected) {
            let page = self.level().page_scroll.clone();
            let (view, mut offset) = (page.bounds(), page.offset());
            let band = sized(56.).to_pixels(window.rem_size());
            // With room for the line around it.
            let room = sized(8.).to_pixels(window.rem_size());
            if card.top() < view.top() + band + room {
                offset.y += view.top() + band + room - card.top();
            } else if card.bottom() + room > view.bottom() {
                offset.y -= card.bottom() + room - view.bottom();
            }
            offset.y = offset.y.min(px(0.));
            return page.set_offset(offset);
        }
        let (view, mut offset) = (row.bounds(), row.offset());
        let edge = sized(edge(self.width)).to_pixels(window.rem_size());
        if card.left() + offset.x < view.left() + edge {
            offset.x = view.left() + edge - card.left();
        } else if card.right() + offset.x > view.right() - edge {
            offset.x = view.right() - edge - card.right();
        }
        offset.x = offset.x.min(px(0.));
        row.set_offset(offset);
    }

    /// What the selection is on, across the top of home: its picture, its name, what is
    /// known of it, and what there is to do with it, to click.
    fn hero(&mut self, width: f32, height: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let selected = self.featured();
        let Some(item) = self.card_item(selected).cloned() else {
            return div().flex_none().h(sized(self.under_bar()));
        };
        let picture = picture_of(&item, WIDE)
            .map(|(image, kind)| (image.clone(), kind))
            .and_then(|(image, kind)| {
                // In steps: a window dragged wider does not ask for every width on the way.
                let points = (width / 320.).ceil() * 320.;
                self.want(image, kind, points, true, window, cx)
            })
            .and_then(|key| self.pictures.get(&key));
        let blur = picture.and_then(|picture| picture.blur.clone());
        let loaded = picture.and_then(|picture| picture.loaded.clone());
        // Another card's picture comes in over the one before it, which stays under it
        // meanwhile: nothing goes dark between two cards. A card with no picture has none
        // under it either.
        let has_picture = picture.is_some();
        let now = loaded.clone().or_else(|| blur.clone());
        match &mut self.hero_shown {
            Some((shown, picture)) if *shown == item.id => *picture = now,
            shown => {
                self.hero_under = shown.take().and_then(|(_, picture)| picture);
                *shown = Some((item.id.clone(), now));
            }
        }
        let before = self.hero_under.clone().filter(|_| has_picture);
        // Each card's coming in is its own: by what the server calls it.
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            item.id.hash(&mut hasher);
            hasher.finish() as usize
        };
        let fade = || Animation::new(HERO_FADE).with_easing(gpui::quadratic);
        let said = label(&item, true);
        let (name, under) = match said.split_once('\n') {
            Some((name, under)) => (name, Some(under.to_owned())),
            None => (said.as_str(), None),
        };
        // The rest of what is known of it, once the selection rested there and the server
        // said so.
        let known = self.known.get(&item.id);
        let facts = (known.is_some() || item.production_year.is_some() || item.runtime.is_some())
            .then(|| facts_line(Some(&item), known));
        let has_page = !matches!(item.kind, ItemKind::Folder | ItemKind::Person);
        // What plays has a button for that and one for its page, wherever its card is;
        // a series has its page, a library is gone into.
        let (word, plays) = match go_word(&item) {
            "play" => ("Play", true),
            "resume" => ("Resume", true),
            _ if has_page => ("More info", false),
            _ => ("Open", false),
        };
        let sign = match (plays, has_page) {
            (true, _) => Some(Icon::Play),
            (false, true) => Some(Icon::About),
            (false, false) => None,
        };
        let go = parts::button("hero-go", Fill::White)
            .debug_selector(|| "hero-go".to_owned())
            .children(sign.map(|sign| sign.sized(18., theme::INK)))
            .child(word)
            .on_click(cx.listener(move |this, _, _, cx| {
                if plays {
                    this.play(selected, cx);
                } else {
                    this.open(selected, false, cx);
                }
            }));
        let about = (plays && has_page).then(|| {
            parts::button("hero-about", Fill::Glass)
                .debug_selector(|| "hero-about".to_owned())
                .child(Icon::About.sized(18., theme::TEXT))
                .child("More info")
                .on_click(cx.listener(move |this, _, _, cx| this.about(selected, cx)))
        });
        let tint = self.ground();
        let ground = |part: f32| parts::faded(tint, part);
        div()
            .debug_selector(|| "hero".to_owned())
            .relative()
            .flex_none()
            .w_full()
            .h(sized(height))
            .bg(rgb(theme::SHELF))
            .children(before.map(|before| {
                img(before)
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            }))
            // The blur stays under the picture, which comes in over it and not over the
            // card before.
            .children(blur.map(|blur| {
                img(blur)
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Fill)
                    .with_animation(("hero-blur", key), fade(), |blur, shown| {
                        blur.opacity(shown)
                    })
            }))
            .children(loaded.map(|loaded| {
                img(loaded)
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .with_animation(("hero-picture", key), fade(), |picture, shown| {
                        picture.opacity(shown)
                    })
            }))
            // A little darker all over, more so where the words are, and into the ground
            // where the rows begin.
            .child(div().absolute().inset_0().bg(ground(0.2)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(relative(0.7))
                    .bg(parts::scrim(Edge::Left, ground(0.94), ground(0.))),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(relative(0.5))
                    .bg(parts::scrim(Edge::Bottom, ground(1.), ground(0.))),
            )
            .child(
                div()
                    .absolute()
                    .left(sized(edge(self.width)))
                    .bottom(sized(16.))
                    .w(sized((width - 2. * edge(width)).min(500.)))
                    .flex()
                    .flex_col()
                    .gap(sized(10.))
                    .child(parts::title(name, if height < 260. { 40. } else { 56. }).line_clamp(2))
                    .children(under.map(|under| {
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(under)
                    }))
                    .children(facts)
                    .children(item.overview.clone().map(|plot| {
                        div()
                            .max_w(sized(430.))
                            .line_clamp(2)
                            .text_ellipsis()
                            .text_color(rgb(theme::TEXT_SOFT))
                            .child(plot)
                    }))
                    .child(
                        div()
                            .pt(sized(4.))
                            .flex()
                            .items_center()
                            .gap(sized(10.))
                            .child(go.when(width < NARROW, |go| go.flex_1()))
                            .children(
                                about.map(|about| {
                                    about.when(width < NARROW, |about| about.flex_1())
                                }),
                            ),
                    )
                    // The words of another card come in with its picture.
                    .with_animation(("hero-words", key), fade(), |words, shown| {
                        words.opacity(shown)
                    }),
            )
    }

    /// Home: what the selection is on across the top, and under that its sections, each a
    /// row under its name. All of it is built; there is not much.
    fn home(
        &mut self,
        width: f32,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        // The picture leaves the first row its room; a window too low for both has the
        // rows, under the bar.
        let top = if height >= HERO_FROM {
            self.hero(width, (height - 250.).clamp(180., 420.), window, cx)
        } else {
            div().flex_none().h(sized(self.under_bar()))
        };
        let mut page = div()
            .id("home")
            .flex_1()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.home_scroll)
            .flex()
            .flex_col()
            .child(top);
        let mut first = 0;
        for (section, (name, count)) in self.sections().into_iter().enumerate() {
            let cards = first..first + count;
            first += count;
            let wider = WIDE.in_row(self.width);
            page = page.child(self.shelf(section, name, cards, WIDE, wider, window, cx));
        }
        self.forget_old_pictures(window, cx);
        page.child(div().flex_none().h(sized(edge(self.width))))
    }

    /// A page about one item: its picture across the top with what is known about it and
    /// what there is to do with it, and under that who is in it and what the server finds
    /// to be like it, each a row.
    fn page(
        &mut self,
        width: f32,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let own = self.level().items.first().cloned();
        let picture = own
            .as_ref()
            .and_then(|item| picture_of(item, WIDE))
            .map(|(image, kind)| (image.clone(), kind))
            .and_then(|(image, kind)| {
                let points = (width / 320.).ceil() * 320.;
                self.want(image, kind, points, true, window, cx)
            })
            .and_then(|key| self.pictures.get(&key));
        let blur = picture.and_then(|picture| picture.blur.clone());
        let loaded = picture.and_then(|picture| picture.loaded.clone());
        // After the page's own card, each section's cards under its name.
        let mut shelves = Vec::new();
        let mut start = 0;
        for (section, (name, count)) in self.sections().into_iter().enumerate() {
            let cards = start..start + count;
            start = cards.end;
            if name.is_empty() {
                continue;
            }
            // Somebody is a round face; the rest is as its kind is.
            let first = self.card_item(cards.start).map(|item| item.kind);
            let shape = match first {
                Some(ItemKind::Episode) => WIDE,
                Some(ItemKind::Person) => FACE,
                _ => POSTER,
            };
            if self.lists(cards.start) {
                shelves.push(self.listing(section, name, cards, window, cx));
                continue;
            }
            let wider = shape.in_row(self.width);
            shelves.push(self.shelf(section, name, cards, shape, wider, window, cx));
        }
        let level = self.level();
        let soft = rgb(theme::TEXT_SOFT);
        let mut words = div()
            .relative()
            .w_full()
            .max_w(sized(640.))
            .pt(sized(self.under_bar() + 56.))
            .px(sized(edge(self.width)))
            .pb(sized(20.))
            .flex()
            .flex_col()
            .gap(sized(10.));
        if let Some(item) = &own {
            let said = label(item, true);
            let (name, under) = match said.split_once('\n') {
                Some((name, under)) => (name, Some(under.to_owned())),
                None => (said.as_str(), None),
            };
            words = words
                .child(parts::title(name, 56.).line_clamp(2).text_ellipsis())
                .children(under.map(|under| {
                    div()
                        .text_size(sized(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(under)
                }));
        }
        // What is known at once, and all of it when the server has answered.
        let details = level.details.as_ref();
        let item = details.map(|details| &details.item).or(own.as_ref());
        let facts = facts_line(item, details);
        if let Some(details) = details {
            words = words
                .child(facts)
                .children(
                    details
                        .tagline
                        .clone()
                        .map(|line| div().font_weight(FontWeight::SEMIBOLD).child(line)),
                )
                .children(details.item.overview.clone().map(|plot| {
                    div()
                        .line_clamp(3)
                        .text_ellipsis()
                        .text_color(soft)
                        .child(plot)
                }));
        } else {
            words = words.child(facts);
        }
        if let Some(item) = level.items.first() {
            words = words.child(self.page_buttons(item, cx));
        }
        // At the page's foot, what else is known: who made it and what its file holds, each
        // under what it is, side by side.
        let known = level.details.as_ref().map(about_facts).unwrap_or_default();
        let about = (!known.is_empty()).then(|| {
            let facts = known.into_iter().map(|(what, said)| {
                div()
                    .max_w(sized(300.))
                    .flex()
                    .flex_col()
                    .gap(sized(2.))
                    .child(
                        div()
                            .text_size(sized(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(theme::TEXT_QUIET))
                            .child(what),
                    )
                    .child(
                        div()
                            .line_clamp(2)
                            .text_ellipsis()
                            .text_size(sized(14.))
                            .text_color(soft)
                            .child(said),
                    )
            });
            div()
                .flex_none()
                .debug_selector(|| "about".to_owned())
                .px(sized(edge(self.width)))
                .pt(sized(8.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(sized(40.))
                        .flex()
                        .items_center()
                        .text_size(sized(18.))
                        .font_weight(FontWeight::BOLD)
                        .child("About"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x(sized(40.))
                        .gap_y(sized(14.))
                        .children(facts),
                )
        });
        let tint = self.ground();
        let ground = |part: f32| parts::faded(tint, part);
        // As high as the window nearly, so that the rows begin where it ends; higher where
        // the words take more.
        let top = div()
            .relative()
            .flex_none()
            .w_full()
            // In a narrow window three fifths of it: the first row shows under it.
            .min_h(sized(if self.narrow {
                (height * 0.6).max(280.)
            } else {
                (height - 120.).max(280.)
            }))
            .flex()
            .flex_col()
            .justify_end()
            .bg(rgb(theme::SHELF))
            .children(
                blur.filter(|_| loaded.is_none())
                    .map(|blur| img(blur).absolute().size_full().object_fit(ObjectFit::Fill)),
            )
            .children(loaded.map(|loaded| {
                img(loaded)
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            }))
            .child(div().absolute().inset_0().bg(ground(0.3)))
            // Darker at the left, where the words are: in a narrow window they are along
            // the bottom, and what is below darkens that.
            .children((!self.narrow).then(|| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(relative(0.85))
                    .bg(parts::scrim(Edge::Left, ground(0.94), ground(0.)))
            }))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(relative(0.6))
                    .bg(parts::scrim(Edge::Bottom, ground(1.), ground(0.))),
            )
            .child(words);
        let page = div()
            .id("page")
            .flex_1()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.level().page_scroll)
            .flex()
            .flex_col()
            .child(top)
            .children(shelves)
            .children(about)
            .child(div().flex_none().h(sized(edge(self.width))));
        self.forget_old_pictures(window, cx);
        page
    }

    /// What a search found: a row to a kind, under the kind's name, as home has its rows.
    fn found(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut shelves = Vec::new();
        let mut start = 0;
        for (section, (name, count)) in self.sections().into_iter().enumerate() {
            let cards = start..start + count;
            start = cards.end;
            // An episode by a picture of it, the rest by their posters.
            let shape = match self.card_item(cards.start).map(|item| item.kind) {
                Some(ItemKind::Episode) => WIDE,
                _ => POSTER,
            };
            let wider = shape.in_row(self.width);
            shelves.push(self.shelf(section, name, cards, shape, wider, window, cx));
        }
        let found = div()
            .id("found")
            .flex_1()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.level().page_scroll)
            .flex()
            .flex_col()
            .children(shelves)
            .child(div().flex_none().h(sized(edge(self.width))));
        self.forget_old_pictures(window, cx);
        found
    }

    /// The buttons of a page about `item`: what the keys do with the page's own item, to
    /// click. The first has the line around it while the selection is on that item, and
    /// each names a controller's button then, while one is in use.
    fn page_buttons(&self, item: &MediaItem, cx: &mut Context<Self>) -> Div {
        let on_own = self.level().selected == 0;
        let kind = cx.try_global::<pad::InUse>().map(|in_use| in_use.0);
        let next = self.level().next.as_ref();
        let acts = page_acts(item, next);
        let goes = acts.first().is_some_and(|(act, _)| *act == Act::Go);
        let plays = next.is_some() || !item.is_folder;
        // The one the keys are on, while they are on the page's own card.
        let keys_on = (!self.acts().is_empty()).then(|| self.lit_act());
        let buttons = acts.into_iter().map(|(act, says)| {
            // A key is not written on what it does: only a controller's button is,
            // while one is in use.
            let (_, button) = act.press();
            let press = kind
                .and_then(|kind| button.map(|button| kind.label(button)))
                .filter(|_| on_own);
            let lit = match act {
                Act::Watched => item.user_data.played,
                Act::Favourite => item.user_data.favorite,
                Act::Go | Act::FromStart => false,
            };
            let name = match act {
                Act::Go => "act-go",
                Act::FromStart => "act-from-start",
                Act::Watched => "act-watched",
                Act::Favourite => "act-favourite",
            };
            let button = match act {
                // One of them leads: the one enter is for.
                Act::Go => parts::button(name, Fill::White)
                    .children(plays.then(|| Icon::Play.sized(18., theme::INK)))
                    .child(says),
                Act::FromStart => parts::button(name, Fill::Glass)
                    .child(Icon::Again.sized(18., theme::TEXT))
                    .child(says),
                // A mark is a sign alone, lit while the item has it: round, and with a
                // controller's button beside it while that says what does it.
                Act::Watched | Act::Favourite => {
                    let (icon, colour) = if act == Act::Watched {
                        (Icon::Check, theme::VOLT)
                    } else {
                        (Icon::Heart, theme::HEART)
                    };
                    let sign = icon.sized(20., if lit { colour } else { theme::TEXT });
                    match press {
                        Some(press) => div()
                            .id((name, 1usize))
                            .flex()
                            .items_center()
                            .gap(sized(6.))
                            .child(parts::round(name, Fill::Glass).child(sign))
                            .child(legend::button(press)),
                        None => parts::round(name, Fill::Glass).child(sign),
                    }
                }
            };
            let button = button
                .debug_selector(|| name.to_owned())
                // The keys are on what the pointer is on.
                .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                    if *over && this.choice.is_none() && parts::selecting(window) {
                        this.on_bar = None;
                        let level = this.level_mut();
                        (level.selected, level.act) = (0, act);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.page_act(act, cx)))
                // In a narrow window the one that leads is as wide as the words over it,
                // and the rest stand under it.
                .when(self.width < NARROW && act == Act::Go, |button| {
                    button.w_full()
                });
            let round = matches!(act, Act::Watched | Act::Favourite);
            let radius = if round { parts::BUTTON / 2. } else { 8. };
            parts::ringed(
                button,
                Some(act) == keys_on && self.choice.is_none(),
                radius,
            )
        });
        div()
            .pt(sized(8.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(sized(10.))
            .children(buttons)
            .when(!goes, |row| {
                row.child(
                    div()
                        .text_size(sized(14.))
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
                "Type what to look for".to_owned()
            }
            None => "Asking the server".to_owned(),
            Some(0) if level.search.is_some() => "Nothing is called that".to_owned(),
            // Home says what it has section by section, a page in its own words.
            Some(_) if self.at_home() || level.about.is_some() => String::new(),
            Some(0) => "Nothing here".to_owned(),
            Some(total) if level.items.len() < total => {
                format!("{} of {total}", level.items.len())
            }
            Some(1) => "1 item".to_owned(),
            Some(total) => format!("{total} items"),
        };
        (status, false)
    }

    /// The bar across the top, which every screen here has: the program's name, home and
    /// the libraries to go to, the search, and who is signed in, which opens the list of
    /// what else there is. `solid` where cards go under it, and not a picture.
    fn bar(&self, solid: bool, cx: &mut Context<Self>) -> Div {
        let here = self.here();
        // What the keys are on has the line around it, and takes them from what they
        // were on when the pointer comes over it.
        let on = self.on_bar.filter(|_| self.choice.is_none());
        let keyed = |item: BarItem, thing: Stateful<Div>, radius: f32| {
            let thing = thing.on_hover(cx.listener(move |this, over: &bool, window, cx| {
                this.point_at_bar(item, *over && parts::selecting(window), cx);
            }));
            parts::ringed(thing, on == Some(item), radius)
        };
        // The libraries by name, as home has them. Where they do not all fit, the line of
        // them goes along under a finger or a wheel.
        let places = {
            let home = parts::place("at-home", "Home", self.at_home())
                .debug_selector(|| "at-home".to_owned())
                .on_click(cx.listener(|this, _, _, cx| this.back_to(0, cx)));
            let home = keyed(BarItem::Home, home, 8.);
            let libraries = self.levels[0]
                .items
                .iter()
                .enumerate()
                .map(|(at, library)| {
                    let place = parts::place(
                        ("library", at),
                        library.name.clone(),
                        here == Some(&library.id),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to_library(at, cx)));
                    keyed(BarItem::Library(at), place, 8.)
                });
            // The line around the one the keys are on takes room around them all, and
            // around each: what brings a place into view brings its line with it.
            let roomy =
                |place: Stateful<Div>| div().flex_none().px(sized(8.)).mx(sized(-8.)).child(place);
            div()
                .id("places")
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .track_scroll(&self.places_scroll)
                .p(sized(8.))
                .mx(sized(-8.))
                .flex()
                .items_center()
                .gap(sized(4.))
                .child(roomy(home))
                .children(libraries.map(roomy).collect::<Vec<_>>())
        };
        let searching = self.level().search.is_some();
        let search = (!searching).then(|| {
            let search = parts::sign("search", Icon::Search, 40.)
                .debug_selector(|| "search".to_owned())
                .on_click(cx.listener(|this, _, _, cx| this.search(cx)));
            keyed(BarItem::Search, search, 20.)
        });
        // Who is signed in: the way to the list of what else there is, where the ways out
        // are, and a stray click does not find them.
        let who = (!searching).then(|| {
            let face = parts::face(&self.connection.who().1, 36.);
            let who = div()
                .id("more")
                .debug_selector(|| "more".to_owned())
                .relative()
                .flex_none()
                .rounded(sized(8.))
                .cursor_pointer()
                .hover(|style| style.opacity(0.85))
                .active(|style| style.opacity(0.7))
                .child(face.debug_selector(|| "signed-in".to_owned()))
                .on_click(cx.listener(|this, _, _, cx| this.choose(Pick::Options, cx)));
            keyed(BarItem::More, who, 8.)
        });
        // The group this user watches with, where there is one: that it is on, how many
        // are in it, and the way to what there is to do about it.
        let together = self.watching.as_ref().filter(|_| !searching);
        let together = together.map(|watching| {
            let together = div()
                .id("together")
                .debug_selector(|| "together".to_owned())
                .flex_none()
                .h(sized(40.))
                .px(sized(10.))
                .flex()
                .items_center()
                .gap(sized(6.))
                .rounded_full()
                .cursor_pointer()
                .hover(|style| style.bg(rgba(theme::ON_PICTURE_HOVER)))
                .active(|style| style.bg(rgba(theme::ON_PICTURE_PRESSED)))
                .child(Icon::Users.sized(20., theme::VOLT))
                .child(
                    div()
                        .text_size(sized(14.))
                        .font_weight(FontWeight::BOLD)
                        .child(watching.members.len().to_string()),
                )
                .on_click(cx.listener(|this, _, _, cx| this.choose(Pick::Group, cx)));
            keyed(BarItem::Together, together, 20.)
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(sized(BAR))
            .px(sized(edge(self.width)))
            .flex()
            .items_center()
            .gap(sized(28.))
            .map(|bar| {
                let tint = self.ground();
                if solid {
                    bar.bg(rgb(tint))
                        .border_b_1()
                        .border_color(rgb(theme::LINE))
                } else {
                    let ground = |part: f32| parts::faded(tint, part);
                    bar.bg(parts::scrim(Edge::Top, ground(0.86), ground(0.)))
                }
            })
            .child(
                div()
                    .id("mark")
                    .flex_none()
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.85))
                    .active(|style| style.opacity(0.7))
                    .child(parts::wordmark(parts::Mark::Blitfin, 20.))
                    .on_click(cx.listener(|this, _, _, cx| this.back_to(0, cx))),
            )
            .child(places)
            .child(
                div()
                    .ml_auto()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(sized(8.))
                    .children(together)
                    .children(search)
                    .children(who),
            )
    }

    /// The bar along the bottom of a narrow window, a phone held upright, where a thumb
    /// is (docs/decisions/0087): home, the libraries, the search, the group watched with
    /// and what else there is, a sign over a word each. It takes the top bar's place.
    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let on = self.on_bar.filter(|_| self.choice.is_none());
        let at = self.bar_place();
        let who = self.connection.who().1;
        let tabs = self.bar_items().into_iter().map(|item| {
            let here = at == Some(item);
            let colour = if here { theme::TEXT } else { theme::TEXT_QUIET };
            let sign = |icon: Icon| icon.sized(22., colour).into_any_element();
            let (sign, name) = match item {
                BarItem::Home => (sign(Icon::Home), "Home"),
                BarItem::Libraries => (sign(Icon::Film), "Libraries"),
                BarItem::Search => (sign(Icon::Search), "Search"),
                // Lit, as the sign of something that is on.
                BarItem::Together => (
                    Icon::Users.sized(22., theme::VOLT).into_any_element(),
                    "Group",
                ),
                BarItem::More | BarItem::Library(_) => {
                    (parts::face(&who, 22.).into_any_element(), "More")
                }
            };
            let tab = parts::tab(item.name(), sign, name, here)
                .debug_selector(move || format!("tab-{}", item.name()))
                .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                    this.point_at_bar(item, *over && parts::selecting(window), cx);
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.on_bar = Some(item);
                    this.bar_pick(cx);
                }));
            parts::ringed(tab, on == Some(item), 8.)
        });
        div()
            .debug_selector(|| "tabs".to_owned())
            .flex_none()
            .w_full()
            .h(sized(TABS))
            .flex()
            .items_center()
            .bg(rgb(self.ground()))
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .children(tabs.collect::<Vec<_>>())
    }

    /// Goes to the library that is home's card `at`, from wherever the user is: what the
    /// names in the bar are for. Home's own selection stays where it was.
    fn go_to_library(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(library) = self.levels[0].items.get(at).cloned() else {
            return;
        };
        self.back_to(0, cx);
        (self.keyboard, self.in_box) = (None, false);
        self.enter(library, cx);
    }

    /// Under the bar, over the cards of a level that is not home nor a page: the way back,
    /// where the user is, how much there is, and in a library what narrows and orders it.
    /// A search has its field there.
    fn head(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let back = parts::sign("back", Icon::Back, 40.)
            .debug_selector(|| "back".to_owned())
            .on_click(cx.listener(|this, _, _, cx| this.back(cx)));
        let head = div()
            .flex_none()
            .pt(sized(self.under_bar() + 16.))
            .pb(sized(10.))
            // The way back stands in the edge, so that the name begins where the cards do.
            .pl(sized(
                (edge(self.width) - parts::sign_room(40.) - 4.).max(4.),
            ))
            .pr(sized(edge(self.width)))
            .flex()
            .items_center()
            .gap(sized(4.));
        // What is searched for, as it is typed. Lit while the keys are its own, or the
        // board's that types into it.
        if self.level().search.is_some() {
            let typing = (self.in_box || self.keyboard.is_some()) && self.on_bar.is_none();
            // Something to click that empties it, while there is something in it.
            let typed = !self.search_field.read(cx).text().is_empty();
            let clear = typed.then(|| {
                parts::sign("search-clear", Icon::Close, 32.)
                    .debug_selector(|| "search-clear".to_owned())
                    .on_click(cx.listener(|this, _, _, cx| this.search_clear(cx)))
            });
            return head.child(back).child(
                div()
                    .id("search-field")
                    .debug_selector(|| "search-field".to_owned())
                    .flex_1()
                    .h(sized(52.))
                    .px(sized(16.))
                    .flex()
                    .items_center()
                    .gap(sized(10.))
                    .rounded(sized(8.))
                    .overflow_hidden()
                    .bg(rgb(theme::RAISED))
                    .border_1()
                    .border_color(rgb(if typing {
                        theme::WHITE
                    } else {
                        theme::LINE_STRONG
                    }))
                    .text_size(sized(18.))
                    // As the button goes down, which is when the field itself takes the keys.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.in_box = true;
                            cx.notify();
                        }),
                    )
                    .child(Icon::Search.sized(20., theme::TEXT_QUIET))
                    .child(div().flex_1().min_w_0().child(self.search_field.clone()))
                    .children(clear),
            );
        }
        // In a library: what it is narrowed down by, and its order. Two things to press,
        // as the libraries people know have them (docs/decisions/0067), each saying how it
        // is where that is not how libraries start. Not in a narrow window: they are in
        // the list of what else there is.
        let level = self.level();
        let choices = level.sortable && wide;
        let open = self.choice.as_ref().map(|choice| choice.of);
        let chip = |id: &'static str, icon: Icon, label: String, of: &'static [Pick], on: bool| {
            let is_open = open.is_some_and(|open| of.contains(&open));
            let colour = if on { theme::VOLT } else { theme::TEXT };
            parts::chip(id, on)
                .debug_selector(move || id.to_owned())
                .max_w(sized(280.))
                .child(icon.sized(16., colour))
                .child(div().min_w_0().truncate().child(label))
                .when(is_open && !on, |chip| chip.bg(rgb(theme::LIT)))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(of[0], cx)))
        };
        let narrowed = !self.narrowing().is_empty();
        let filter = choices.then(|| {
            const OF: &[Pick] = &[Pick::Filter, Pick::Genre, Pick::Year, Pick::Shown];
            chip("filter", Icon::Filter, self.filter_label(), OF, narrowed)
        });
        let order = choices.then(|| {
            chip(
                "order",
                Icon::Sort,
                self.sort_label(),
                &[Pick::Order],
                false,
            )
        });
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
        // Where this is, over its name: each level between home and here a way back to
        // it. Home is in the bar.
        let last = self.levels.len() - 1;
        let between = self.levels.iter().enumerate().skip(1).take(last - 1);
        let crumbs: Vec<AnyElement> = between
            .flat_map(|(depth, level)| {
                let crumb = div()
                    .id(("crumb", depth))
                    .flex_none()
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT)))
                    .child(level.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.back_to(depth, cx)));
                [
                    crumb.into_any_element(),
                    div().flex_none().child("›").into_any_element(),
                ]
            })
            .collect();
        // In a narrow window the two are signs at the head's end, as the libraries
        // people know have them on a phone, and what is said of the library stands
        // under its name.
        let signs = (level.sortable && !wide).then(|| {
            let filter = parts::sign("filter", Icon::Filter, 40.)
                .debug_selector(|| "filter".to_owned())
                .when(narrowed, |sign| sign.bg(rgba(theme::VOLT_WASH)))
                .on_click(cx.listener(|this, _, _, cx| this.choose(Pick::Filter, cx)));
            let order = parts::sign("order", Icon::Sort, 40.)
                .debug_selector(|| "order".to_owned())
                .on_click(cx.listener(|this, _, _, cx| this.choose(Pick::Order, cx)));
            [filter, order]
        });
        let under = (!wide && !status.is_empty()).then(|| {
            div()
                .truncate()
                .text_size(sized(13.))
                .text_color(rgb(theme::TEXT_QUIET))
                .child(std::mem::take(&mut status))
        });
        head.child(back)
            .child(
                div()
                    .min_w_0()
                    .when(!wide, Styled::flex_1)
                    .flex()
                    .flex_col()
                    .debug_selector(|| "path".to_owned())
                    .children((!crumbs.is_empty()).then(|| {
                        div()
                            .flex()
                            .gap(sized(6.))
                            .text_size(sized(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_QUIET))
                            .children(crumbs)
                    }))
                    .child(parts::title(&level.name, 40.).truncate())
                    .children(under),
            )
            .children(wide.then(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(sized(10.))
                    .pt(sized(10.))
                    .truncate()
                    .text_size(sized(14.))
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(status)
            }))
            .children(filter)
            .children(order.map(|order| order.ml(sized(8.))))
            .children(signs.into_iter().flatten())
    }
}

impl Browse {
    /// What stands where the cards would be while there are none: the mark, lit block by
    /// block while the server is asked, and the words for nothing having come of it.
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
                .gap(sized(14.))
                .text_color(rgb(theme::TEXT_SOFT))
                .children(asking.then(|| parts::waiting(parts::Mark::Blitfin, 44.)))
                .children((!wrong).then_some(status))
                // And what to try, where a search found nothing.
                .children((level.search.is_some() && level.total == Some(0)).then(|| {
                    div()
                        .text_size(sized(14.))
                        .text_color(rgb(theme::TEXT_QUIET))
                        .child("A search looks for part of a name: try fewer letters.")
                })),
        )
    }

    /// What went wrong, on a plate of its own, whole; and beside it a way to ask again
    /// where the level would not load.
    fn trouble_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (problem, true) = self.status() else {
            return None;
        };
        let again = self.level().problem.is_some().then(|| {
            // Enter asks again too where there is nothing else for it to do.
            let press = (self.card_count() == 0)
                .then(|| legend::press(pad::Button::Accept, cx))
                .flatten();
            parts::button("again", Fill::Plain)
                .debug_selector(|| "again".to_owned())
                .child(Icon::Again.sized(18., theme::TEXT))
                .child("Try again")
                .children(press)
                .on_click(cx.listener(|this, _, _, cx| this.retry(cx)))
        });
        Some(
            div()
                .flex_none()
                .mx(sized(edge(self.width)))
                .mb(sized(12.))
                .pl(sized(16.))
                .pr(sized(8.))
                .py(sized(8.))
                .min_h(sized(60.))
                .flex()
                .items_center()
                .gap(sized(12.))
                .rounded(sized(8.))
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::LINE))
                .child(Icon::About.sized(20., theme::WRONG))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(theme::TEXT))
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
        let elsewhere = self.choice.is_some() || self.on_bar.is_some();
        let in_box = searching && self.in_box && !typing && !elsewhere;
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
        let shape = if searching {
            // What is found is of all kinds; posters are what most of it has.
            POSTER
        } else {
            Shape::of(&self.level().items)
        };
        // In the lengths this is written in, which the window may draw bigger.
        let times = size::times(window);
        let width = f32::from(window.viewport_size().width) / times;
        let height = f32::from(window.viewport_size().height) / times;
        self.width = width;
        self.columns = shape.columns(width);
        self.wider = shape.wider(width, self.columns);
        // Where the selection went scrolls into view as this is laid out, after the bar was
        // made: once more then, for the bar to know what is under it.
        if self.reveal {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        self.reveal_selected(window);
        self.reveal_place();
        let wide = width >= NARROW;
        (self.selecting, self.narrow) = (parts::selecting(window), !wide);
        // Home and a page begin under the bar with a picture; the rest with a name.
        let in_rows = self.pictured();
        let nothing = self.nothing_yet();
        let head = (!in_rows).then(|| self.head(wide, cx));
        // Each with the bar that says how far it goes (`app::scrollbar`).
        let cards: AnyElement = if let Some(nothing) = nothing {
            nothing.into_any_element()
        } else if self.at_home() {
            let home = self.home(width, height, window, cx);
            app::scrollbar::beside(home, "home-bar", &self.home_scroll).into_any_element()
        } else if self.level().about.is_some() {
            let page = self.page(width, height, window, cx);
            let scroll = self.level().page_scroll.clone();
            app::scrollbar::beside(page, ("page-bar", depth), &scroll).into_any_element()
        } else if self.level().search.is_some() {
            let found = self.found(window, cx);
            let scroll = self.level().page_scroll.clone();
            app::scrollbar::beside(found, ("found-bar", depth), &scroll).into_any_element()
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
        // What went wrong: under the name where there is one, and under the bar otherwise.
        let trouble = self.trouble_line(cx).map(|trouble| {
            if in_rows {
                trouble
                    .absolute()
                    .top(sized(self.under_bar() + 8.))
                    .left_0()
                    .right_0()
            } else {
                trouble
            }
        });
        // Over a picture the bar lets it through, until the rows have come up under it.
        let scrolled = if self.at_home() {
            self.home_scroll.offset().y < px(0.)
        } else {
            self.level().page_scroll.offset().y < px(0.)
        };
        let solid = !in_rows || scrolled || (self.at_home() && height < HERO_FROM);
        let (trouble_under, trouble_over) = if in_rows {
            (None, trouble)
        } else {
            (trouble, None)
        };
        // A question is asked in the middle of the screen, the rest behind it darker.
        let asked = self.choice.as_ref().is_some_and(|choice| choice.of.asks());
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(self.ground()))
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
                if this.on_bar.is_some() {
                    return this.bar_pick(cx);
                }
                // Nothing to open, and something went wrong: asked again.
                if this.card_count() == 0 && this.level().problem.is_some() {
                    return this.retry(cx);
                }
                // Out of the search's field first: no card was lit to open.
                if this.leave_field(cx) {
                    return;
                }
                // On a page's own card, the button the keys are on.
                if this.acts().is_empty() {
                    this.open(this.level().selected, false, cx);
                } else {
                    this.page_act(this.lit_act(), cx);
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
            .children(head)
            .children(trouble_under)
            .child(cards)
            // What to press here: a controller's buttons while one is in use, or the keys
            // when they are asked for, under the cards, which it would cover the names
            // of. The board of keys has a line of its own.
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
                            .debug_selector(|| "legend".to_owned())
                            .flex_none()
                            .h(sized(60.))
                            .px(sized(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .child(line)
                    }),
            )
            // A page in a narrow window has its way back over its picture: no bar there
            // has one. Over what came up under it, it stands in a band of the ground's
            // colour with the page's name, as the bar across the top is solid there.
            .children((!wide && self.level().about.is_some()).then(|| {
                let back = parts::sign("page-back", Icon::Back, 40.)
                    .debug_selector(|| "page-back".to_owned())
                    .on_click(cx.listener(|this, _, _, cx| this.back(cx)));
                let band = div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .p(sized(6.))
                    .flex()
                    .items_center()
                    .gap(sized(6.));
                if scrolled {
                    band.debug_selector(|| "page-band".to_owned())
                        .occlude()
                        .bg(rgb(self.ground()))
                        .border_b_1()
                        .border_color(rgb(theme::LINE))
                        .child(back)
                        .child(
                            parts::title(&self.level().name, 18.)
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        )
                } else {
                    band.child(back.bg(rgba(theme::SHADE)))
                }
            }))
            .children(trouble_over)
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
            // The bar: across the top over all of that, or in a narrow window along the
            // bottom, under it.
            .child(if wide {
                self.bar(solid, cx)
            } else {
                self.tabs(cx)
            })
            // A click beside a list that is open closes it, and is for nothing under it.
            .children(self.choice.is_some().then(|| {
                div()
                    .id("beside-choice")
                    .absolute()
                    .inset_0()
                    .occlude()
                    // Darker behind a question, and behind a list that came up from
                    // the bottom of a narrow window, which is over all of it.
                    .when(asked || !wide, |beside| beside.bg(rgba(theme::VEIL)))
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

    /// Sections that all have `columns` cards to a row.
    fn rows(sections: &[usize], columns: usize) -> Vec<Range<usize>> {
        let sections: Vec<_> = sections.iter().map(|count| (*count, columns)).collect();
        rows_by(&sections)
    }

    #[test]
    fn a_list_among_rows_is_gone_through_card_by_card() {
        // A page in a narrow window: its own card, three episodes one under the other,
        // and a row of two that goes sideways.
        let page = rows_by(&[(1, usize::MAX), (3, 1), (2, usize::MAX)]);
        assert_eq!(page, [0..1, 1..2, 2..3, 3..4, 4..6]);
        let downward: Vec<_> =
            std::iter::successors(Some(0), |at| vertical(&page, *at, true)).collect();
        assert_eq!(downward, [0, 1, 2, 3, 4]);
        // Up from the row's second card is the list's last, and on up through it.
        assert_eq!(vertical(&page, 5, false), Some(3));
        assert_eq!(vertical(&page, 3, false), Some(2));
        assert_eq!(vertical(&page, 1, false), Some(0));
    }

    #[test]
    fn as_many_cards_as_fit_and_never_none() {
        // 960 wide: 48 at either edge leaves 864, which seven posters of 108 and six gaps of
        // 12 fit into (828) and eight do not (948); of the wide ones, three (744) and not
        // four.
        assert_eq!(POSTER.columns(960.), 7);
        assert_eq!(WIDE.columns(960.), 3);
        // A narrow window has less around its cards, and draws them a little smaller for
        // one more to fit: a phone held upright has three posters across.
        assert_eq!(POSTER.columns(360.), 3);
        assert_eq!(POSTER.columns(411.), 3);
        assert_eq!(POSTER.columns(16. + 91.8 + 16.), 1);
        assert_eq!(POSTER.columns(16. + 91.8 + 12. + 91.8 + 16.), 2);
        assert_eq!(POSTER.columns(16. + 91.8 + 12. + 90.8 + 16.), 1);
        // Of wide ones it has a list, one to a row, each picture as wide as a list's
        // whatever the window; a window that is not narrow has them side by side.
        for width in [320., 360., 412., 500., 639.] {
            assert!(WIDE.listed(width) && !POSTER.listed(width), "{width}");
            assert_eq!(WIDE.columns(width), 1, "{width}");
            assert_eq!(WIDE.width * WIDE.wider(width, 1), LIST_PICTURE, "{width}");
        }
        assert!(!WIDE.listed(640.));
        assert_eq!(WIDE.columns(640.), 2);
        // And of what goes sideways it shows that it goes on.
        let across =
            |shape: Shape, width: f32| (width - 16.) / (shape.width * shape.in_row(width) + GAP);
        assert!(
            (2.2..2.5).contains(&across(WIDE, 360.)),
            "{}",
            across(WIDE, 360.)
        );
        assert!(
            (3.2..3.5).contains(&across(POSTER, 411.)),
            "{}",
            across(POSTER, 411.)
        );
        assert_eq!(POSTER.in_row(960.), IN_ROW);
        assert_eq!(WIDE.in_row(960.), 1.);
        assert_eq!(POSTER.columns(10.), 1);
        assert_eq!(WIDE.columns(0.), 1);
        // Drawn as much wider as fills the row: its end is as far from the right edge as
        // its beginning from the left. Never smaller than the shape.
        for (shape, width) in [(POSTER, 960.), (WIDE, 960.), (POSTER, 1280.), (WIDE, 700.)] {
            let columns = shape.columns(width);
            let wider = shape.wider(width, columns);
            let row = columns as f32 * shape.width * wider + (columns - 1) as f32 * GAP;
            assert!(
                (row + 2. * edge(width) - width).abs() < 0.01,
                "{shape:?} in {width}"
            );
            assert!((1. ..2.).contains(&wider));
        }
        // But for a narrow window's, which may be a little smaller for one more to fit.
        for width in [360., 411., 480.] {
            let columns = POSTER.columns(width);
            let wider = POSTER.wider(width, columns);
            let row = columns as f32 * POSTER.width * wider + (columns - 1) as f32 * GAP;
            assert!((row + 2. * edge(width) - width).abs() < 0.01, "{width}");
            assert!((0.85..1.3).contains(&wider), "{wider} in {width}");
        }
        assert_eq!(POSTER.wider(10., 1), 0.85);
    }

    #[test]
    fn cards_asked_for_again_come_over_the_ones_in_their_places() {
        let named = |names: &[&str]| -> Vec<MediaItem> {
            let cards = names.iter().map(|name| item(ItemKind::Movie, name));
            cards.collect()
        };
        let names = |cards: &[MediaItem]| -> Vec<String> {
            cards.iter().map(|card| card.name.clone()).collect()
        };
        // Five shown; the server has four now, and says so two at a time.
        let mut cards = named(&["a", "b", "c", "d", "e"]);
        let mut placed = 0;
        place(&mut cards, &mut placed, named(&["a", "B"]));
        // The level is no shorter meanwhile: whoever is on the fifth card stays on it.
        assert_eq!(names(&cards), ["a", "B", "c", "d", "e"]);
        place(&mut cards, &mut placed, named(&["c", "D"]));
        assert_eq!(
            (names(&cards), placed),
            (
                vec!["a", "B", "c", "D", "e"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                4
            )
        );
        // And one that has more than was shown grows by the rest.
        let mut cards = named(&["a"]);
        let mut placed = 0;
        place(&mut cards, &mut placed, named(&["a", "b", "c"]));
        assert_eq!(
            (names(&cards), placed),
            (
                vec!["a", "b", "c"].into_iter().map(String::from).collect(),
                3
            )
        );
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
        season.series_name = Some("Some Show".to_owned());
        assert_eq!(label(&season, true), "Some Show\nSeason 2");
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
            studios: vec!["A Studio".to_owned()],
            picture: Some(domain::PictureFacts {
                width: 3840,
                height: 1600,
                range: Some("HDR10".to_owned()),
            }),
            audio_languages: vec!["eng".to_owned(), "por".to_owned()],
            subtitle_languages: Vec::new(),
        };
        // At the page's foot: who made it and what its file holds, and nothing of what
        // is not known. A film cut wide is as fine as it is wide.
        assert_eq!(
            about_facts(&details),
            [
                ("Directed by", "Grace".to_owned()),
                ("Studio", "A Studio".to_owned()),
                ("Video", "4K · HDR10".to_owned()),
                ("Audio", "English, Portuguese".to_owned()),
            ]
        );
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
        let cards = page_cards(
            &details,
            Vec::new(),
            vec![item(ItemKind::Movie, "Another film")],
        );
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
    fn a_group_says_who_else_is_in_it() {
        let watching = |members: &[&str]| Watching {
            name: "ada's group".to_owned(),
            members: members.iter().map(|name| (*name).to_owned()).collect(),
            apart: false,
            order: None,
        };
        assert_eq!(watching(&["ada"]).with("ada"), "Nobody else is here yet");
        assert_eq!(watching(&["ada", "bo"]).with("ada"), "With bo");
        assert_eq!(watching(&["bo", "ada", "cy"]).with("ada"), "With bo and cy");
        let four = watching(&["ada", "bo", "cy", "di"]);
        assert_eq!(four.with("ada"), "With bo, cy and di");
    }

    #[test]
    fn the_row_for_how_a_group_goes_on_goes_round_all_three() {
        let mut said = vec![repeat_word(GroupRepeat::Off)];
        let mut repeat = GroupRepeat::Off;
        for _ in 0..3 {
            repeat = repeat_after(repeat);
            said.push(repeat_word(repeat));
        }
        assert_eq!(said, ["Off", "All", "One", "Off"]);
    }

    #[test]
    fn the_list_of_more_is_in_parts() {
        let parts: Vec<u8> = Opt::ALL.into_iter().map(Opt::part).collect();
        assert!(parts.is_sorted(), "{parts:?}");
        assert_eq!(Opt::Search.part(), 0);
        // What is set is apart from what is done to a card, and from the ways out.
        assert_ne!(Opt::Settings.part(), Opt::FromStart.part());
        assert_eq!(Opt::Settings.part(), Opt::Keys.part());
        assert_ne!(Opt::Settings.part(), Opt::Switch.part());
    }

    #[test]
    fn a_card_plays_only_where_its_row_is_about_going_on() {
        let mut film = item(ItemKind::Movie, "A film");
        film.playable = Some(MediaKind::Video);
        assert!(plays_when_picked(
            &film,
            None,
            false,
            Some("Continue watching")
        ));
        assert!(plays_when_picked(&film, None, false, Some("Next up")));
        // What is new opens its page, and so does a card in a library or in a search.
        assert!(!plays_when_picked(
            &film,
            None,
            false,
            Some("Latest in Movies")
        ));
        assert!(!plays_when_picked(&film, None, false, None));
        assert!(plays_when_picked(&film, None, true, None));
        // On a page: its own card and its season's episodes, not what is like it.
        assert!(plays_when_picked(&film, Some(true), false, None));
        assert!(!plays_when_picked(&film, Some(false), false, None));
        // A series plays nowhere by itself: its page has what goes on.
        let mut series = item(ItemKind::Series, "A show");
        series.is_folder = true;
        assert!(!plays_when_picked(&series, None, false, Some("Next up")));
        assert!(!plays_when_picked(&series, Some(true), false, None));
    }

    #[test]
    fn a_page_has_a_button_for_what_enter_will_do() {
        let said = |item: &MediaItem| -> Vec<String> {
            let acts = page_acts(item, None);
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
        let acts = page_acts(&movie, None);
        assert_eq!(acts[0], (Act::Go, "Resume from 1:33".to_owned()));
        assert_eq!(acts[1], (Act::FromStart, "Play from the start".to_owned()));
        let mut series = item(ItemKind::Series, "A show");
        series.is_folder = true;
        // What it holds is the row beneath; a collection is gone into.
        assert_eq!(said(&series)[0], "Mark watched");
        let mut collection = item(ItemKind::Collection, "A set");
        collection.is_folder = true;
        assert_eq!(said(&collection)[0], "Open");
        // Its next episode known, the series goes on with that one.
        let mut next = item(ItemKind::Episode, "Second");
        (next.parent_index_number, next.index_number) = (Some(2), Some(4));
        let acts = page_acts(&series, Some(&next));
        assert_eq!(acts[0], (Act::Go, "Play S2:E4".to_owned()));
        next.user_data.resume_position = Duration::from_secs(5);
        assert_eq!(page_acts(&series, Some(&next))[0].1, "Resume S2:E4");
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
    fn the_list_of_libraries_has_the_libraries_and_no_row_before_them() {
        let list = |of| Choice {
            of,
            rows: Some(vec!["Movies".to_owned(), "Shows".to_owned()]),
            problem: None,
            selected: 0,
            current: None,
            parts: Vec::new(),
            options: Vec::new(),
            scroll: UniformListScrollHandle::default(),
            _loading: Task::ready(()),
        };
        // A row to a library, so the row picked is the library's place among them.
        let libraries = list(Pick::Libraries);
        assert_eq!(libraries.names().unwrap(), ["Movies", "Shows"]);
        assert_eq!(libraries.last(), 1);
        // Every other list has a row of its own first.
        let genres = list(Pick::Genre);
        assert_eq!(genres.names().unwrap().len(), 3);
        assert_eq!(genres.last(), 2);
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
        // Rows that go sideways have all of their section each, however long it is.
        let sideways = rows(&[2, 5, 1], usize::MAX);
        assert_eq!(sideways, [0..2, 2..7, 7..8]);
        // Down from the fourth of five to a row of one, and up to a row of two: their last.
        assert_eq!(vertical(&sideways, 5, true), Some(7));
        assert_eq!(vertical(&sideways, 5, false), Some(1));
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
