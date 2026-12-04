//! What the server has, as grids of pictures to walk through: the libraries at the top, and
//! down through whatever opens (a library, a series, a season) to what plays.

use crate::{paths, server::Connection};
use app::Icon;
use domain::{ImageKind, ItemId, ItemKind, MediaItem, MediaKind};
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Image, ImageFormat, KeyBinding, ObjectFit,
    ScrollStrategy, Stateful, Task, UniformListScrollHandle, Window, actions, div, img, prelude::*,
    px, relative, rgb, rgba, uniform_list,
};
use images::{ImageRequest, Images, blurhash};
use jellyfin::{ItemQuery, SortBy};
use platform::storage::FileBlobs;
use std::{collections::HashMap, future::Future, ops::Range, pin::Pin, rc::Rc, sync::Arc};

actions!(browse, [MoveLeft, MoveRight, MoveUp, MoveDown, Open, Back]);

/// The key context of the grid.
const CONTEXT: &str = "Browse";

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", MoveLeft, context),
        KeyBinding::new("right", MoveRight, context),
        KeyBinding::new("up", MoveUp, context),
        KeyBinding::new("down", MoveDown, context),
        KeyBinding::new("enter", Open, context),
        KeyBinding::new("escape", Back, context),
        KeyBinding::new("backspace", Back, context),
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
/// Sixteen to nine, as stills from an episode and a library's picture are.
const WIDE: Shape = Shape {
    width: 240.,
    height: 135.,
};

impl Shape {
    /// The shape that suits what a level holds, going by its first item.
    fn of(items: &[MediaItem], top: bool) -> Self {
        match items.first() {
            Some(item) if item.kind == ItemKind::Episode => WIDE,
            Some(_) if top => WIDE,
            _ => POSTER,
        }
    }

    fn row_height(self) -> f32 {
        self.height + 6. + NAME_HEIGHT + GAP
    }

    /// How many cards fit side by side in a window `width` wide. Never none.
    fn columns(self, width: f32) -> usize {
        (((width - 2. * EDGE + GAP) / (self.width + GAP)).floor() as usize).max(1)
    }
}

/// Room for two lines of a name.
const NAME_HEIGHT: f32 = 40.;
const GAP: f32 = 16.;
const EDGE: f32 = 24.;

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

/// What a card says under its picture.
fn label(item: &MediaItem) -> String {
    match (item.kind, item.index_number) {
        (ItemKind::Episode, Some(number)) => format!("{number}. {}", item.name),
        _ => item.name.clone(),
    }
}

/// How far through an item the user is, from 0 to 1, if they are somewhere in the middle.
fn progress(item: &MediaItem) -> Option<f32> {
    let (at, of) = (item.user_data.resume_position, item.runtime?);
    (!at.is_zero() && !of.is_zero()).then(|| (at.as_secs_f32() / of.as_secs_f32()).clamp(0., 1.))
}

type Fetching = Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>;
type Fetch = Box<dyn Fn(ImageRequest) -> Fetching>;

/// Which picture: the item it belongs to, and its tag. Two seasons showing their series'
/// picture show the same one.
type PictureKey = (ItemId, String);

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
    /// The folder whose contents these are. `None` at the top, where the libraries are.
    parent: Option<ItemId>,
    items: Vec<MediaItem>,
    /// How many the server says there are; `None` until it has answered.
    total: Option<usize>,
    problem: Option<String>,
    selected: usize,
    scroll: UniformListScrollHandle,
    /// Dropped with the level, which stops asking for what nobody looks at any more.
    loading: Task<()>,
}

impl Level {
    fn new(name: String, parent: Option<ItemId>) -> Self {
        Self {
            name,
            parent,
            items: Vec::new(),
            total: None,
            problem: None,
            selected: 0,
            scroll: UniformListScrollHandle::default(),
            loading: Task::ready(()),
        }
    }
}

/// The user picked something to play: `items[start]`, and the rest of `items` around it in
/// the order they follow one another.
pub(crate) struct Play {
    pub items: Vec<MediaItem>,
    pub start: usize,
}

impl EventEmitter<Play> for Browse {}

pub(crate) struct Browse {
    connection: Connection,
    /// `None` when there is nowhere to keep pictures; `trouble` says so.
    images: Option<Rc<Images<Fetch>>>,
    /// Something wrong that is not about one level.
    trouble: Option<String>,
    /// From the top down to where the user is. Never empty.
    levels: Vec<Level>,
    pictures: HashMap<PictureKey, Picture>,
    /// Counts up with every card put on screen.
    shown: u64,
    /// As of the last render.
    columns: usize,
    focus: FocusHandle,
}

impl Browse {
    pub(crate) fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        let (images, trouble) = match paths::cache_dir() {
            Ok(dir) => {
                let server = connection.clone();
                let fetch: Fetch = Box::new(move |request| Box::pin(server.image(request)));
                let cache = Box::new(FileBlobs::new(dir.join("pictures")));
                let images = Images::new(connection.server_id.clone(), cache, fetch);
                (Some(Rc::new(images)), None)
            }
            Err(problem) => (None, Some(problem)),
        };
        let mut this = Self {
            connection,
            images,
            trouble,
            levels: vec![Level::new("Home".to_owned(), None)],
            pictures: HashMap::new(),
            shown: 0,
            columns: 1,
            focus: cx.focus_handle(),
        };
        this.reload(cx);
        this
    }

    /// Where the user is.
    fn level(&self) -> &Level {
        // There is always the top.
        &self.levels[self.levels.len() - 1]
    }

    fn level_mut(&mut self) -> &mut Level {
        let last = self.levels.len() - 1;
        &mut self.levels[last]
    }

    /// Asks the server again for what is where the user is, page by page. What is shown stays
    /// until the first page of the new answer is there.
    // ponytail: every page is fetched, one after the other, whether anyone scrolls there or
    // not. Fetch by what is on screen once a library is big enough for that to matter.
    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        let connection = self.connection.clone();
        let depth = self.levels.len() - 1;
        let parent = self.level().parent.clone();
        self.level_mut().loading = cx.spawn(async move |this, cx| {
            let mut start = 0;
            loop {
                let page = connection
                    .items(ItemQuery {
                        parent: parent.clone(),
                        sort: Some(SortBy::Name),
                        start,
                        limit: Some(PAGE),
                        ..ItemQuery::default()
                    })
                    .await;
                let more = this.update(cx, |this, cx| {
                    // The level this was asked for; it is dropped with its task otherwise.
                    let level = this.levels.get_mut(depth)?;
                    cx.notify();
                    match page {
                        Ok(page) => {
                            if start == 0 {
                                level.items.clear();
                                level.problem = None;
                            }
                            let got = page.items.len();
                            level.items.extend(page.items);
                            level.total = Some(page.total);
                            let last = level.items.len().saturating_sub(1);
                            level.selected = level.selected.min(last);
                            Some(got > 0 && level.items.len() < page.total)
                        }
                        Err(problem) => {
                            level.problem = Some(problem);
                            None
                        }
                    }
                });
                // Also when the grid itself is gone.
                if !matches!(more, Ok(Some(true))) {
                    break;
                }
                start += PAGE;
            }
        });
    }

    /// What to give the keyboard to for the grid to have it.
    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The names of the levels from the top to here.
    fn path(&self) -> String {
        let names: Vec<&str> = self
            .levels
            .iter()
            .map(|level| level.name.as_str())
            .collect();
        names.join("  ›  ")
    }

    /// For a scripted run: where the user is, how many items there are, how many of their
    /// pictures have arrived, which item is selected, and what went wrong if anything did.
    pub(crate) fn summary(&self) -> (String, usize, usize, Option<&str>, Option<&str>) {
        let level = self.level();
        let pictures = level
            .items
            .iter()
            .filter_map(|item| item.primary_image.as_ref())
            .filter(|image| {
                let key = (image.item.clone(), image.tag.clone());
                self.pictures
                    .get(&key)
                    .is_some_and(|picture| picture.loaded.is_some())
            })
            .count();
        let selected = level
            .items
            .get(level.selected)
            .map(|item| item.name.as_str());
        let problem = level.problem.as_deref().or(self.trouble.as_deref());
        (self.path(), level.items.len(), pictures, selected, problem)
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let columns = self.columns;
        let level = self.level_mut();
        level.selected = index.min(level.items.len().saturating_sub(1));
        level
            .scroll
            .scroll_to_item(level.selected / columns, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Moves the selection by `by` cards, staying where it is at either end.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let target = self.level().selected.saturating_add_signed(by);
        if target < self.level().items.len() {
            self.select(target, cx);
        }
    }

    /// Goes into what opens, plays what plays.
    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.level().items.get(index).cloned() else {
            return;
        };
        self.level_mut().selected = index;
        if item.is_folder {
            self.levels.push(Level::new(item.name, Some(item.id)));
            self.reload(cx);
            cx.notify();
        } else if item.playable == Some(MediaKind::Video) {
            cx.emit(self.run_from(index));
        } else {
            log::warn!("{:?} neither opens nor plays as video", item.name);
        }
    }

    /// What picking the item at `index` plays. An episode brings its season along, so that the
    /// next one follows; anything else plays alone.
    fn run_from(&self, index: usize) -> Play {
        let items = &self.level().items;
        if items[index].kind != ItemKind::Episode {
            return Play {
                items: vec![items[index].clone()],
                start: 0,
            };
        }
        let plays = |item: &&MediaItem| item.playable == Some(MediaKind::Video);
        Play {
            start: items[..index].iter().filter(plays).count(),
            items: items.iter().filter(plays).cloned().collect(),
        }
    }

    /// Back up one level, unless this is the top.
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.levels.len() > 1 {
            self.levels.pop();
            // What was watched down there may show up here.
            self.reload(cx);
            cx.notify();
        }
    }

    /// Makes sure the picture of the item at `index` is there or on its way, and notes that
    /// it is on screen now. Returns which picture that is, if the item has one.
    fn want_picture(
        &mut self,
        index: usize,
        shape: Shape,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<PictureKey> {
        self.shown += 1;
        let image = self.level().items[index].primary_image.clone()?;
        let key = (image.item.clone(), image.tag.clone());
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
        let width = (shape.width * window.scale_factor()).ceil() as u32;
        let request = ImageRequest::new(image.item, ImageKind::Primary, image.tag, width);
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
    ) -> Stateful<Div> {
        let picture = self
            .want_picture(index, shape, window, cx)
            .and_then(|key| self.pictures.get(&key));
        let blur = picture.and_then(|picture| picture.blur.clone());
        let loaded = picture.and_then(|picture| picture.loaded.clone());
        let level = self.level();
        let item = &level.items[index];
        let selected = index == level.selected;
        let (progress, played) = (progress(item), item.user_data.played);
        let name = label(item);
        div()
            .id(("card", index))
            .debug_selector(|| format!("card-{index}"))
            .w(px(shape.width))
            .flex()
            .flex_col()
            .gap(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open(index, cx)))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(shape.height))
                    .rounded_md()
                    .overflow_hidden()
                    .bg(rgb(0x1f2937))
                    .border_2()
                    .border_color(if selected {
                        rgb(0x60a5fa)
                    } else {
                        rgb(0x0b0f19)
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
                    // Seen to the end: a mark in the corner.
                    .when(played, |picture| {
                        picture.child(
                            div()
                                .absolute()
                                .top_1()
                                .right_1()
                                .p(px(2.))
                                .rounded_full()
                                .bg(rgb(0x2563eb))
                                .child(Icon::Check.element().size_3().text_color(rgb(0xffffff))),
                        )
                    })
                    // Left in the middle: how far, along the bottom.
                    .children(progress.map(|progress| {
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(4.))
                            .bg(rgba(0x00000099))
                            .child(div().h_full().w(relative(progress)).bg(rgb(0x60a5fa)))
                    })),
            )
            .child(
                div()
                    .h(px(NAME_HEIGHT))
                    .overflow_hidden()
                    .text_sm()
                    .text_color(if selected {
                        rgb(0xf9fafb)
                    } else {
                        rgb(0xd1d5db)
                    })
                    .child(name),
            )
    }

    fn rows(
        &mut self,
        rows: Range<usize>,
        shape: Shape,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let columns = self.columns;
        let rows = rows
            .map(|row| {
                let cards = (row * columns..self.level().items.len().min((row + 1) * columns))
                    .map(|index| self.card(index, shape, window, cx));
                div()
                    .h(px(shape.row_height()))
                    .px(px(EDGE))
                    .flex()
                    .gap(px(GAP))
                    .children(cards.collect::<Vec<_>>())
            })
            .collect();
        self.forget_old_pictures(window, cx);
        rows
    }

    /// What is said about where the user is: a problem (`true`), or how much there is.
    fn status(&self) -> (String, bool) {
        let level = self.level();
        if let Some(problem) = level.problem.as_ref().or(self.trouble.as_ref()) {
            return (problem.clone(), true);
        }
        let status = match level.total {
            None => "asking the server".to_owned(),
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
    fn heading(&self, cx: &mut Context<Self>) -> Div {
        let back = (self.levels.len() > 1).then(|| {
            div()
                .id("back")
                .debug_selector(|| "back".to_owned())
                .p_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(0x1f2937)))
                .child(Icon::Back.element().size_5().text_color(rgb(0xf9fafb)))
                .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
        });
        let (status, wrong) = self.status();
        div()
            .flex_none()
            .h(px(52.))
            .px(px(EDGE))
            .flex()
            .items_center()
            .gap_3()
            .children(back)
            .child(div().child(self.path()))
            .child(
                div()
                    .text_sm()
                    .text_color(if wrong { rgb(0xfca5a5) } else { rgb(0x9ca3af) })
                    .child(status),
            )
    }
}

impl Render for Browse {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let depth = self.levels.len() - 1;
        let shape = Shape::of(&self.level().items, depth == 0);
        self.columns = shape.columns(f32::from(window.viewport_size().width));
        let rows = self.level().items.len().div_ceil(self.columns);
        let scroll = self.level().scroll.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x0b0f19))
            .text_color(rgb(0xf9fafb))
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.step(-(this.columns as isize), cx);
            }))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.step(this.columns as isize, cx);
            }))
            .on_action(cx.listener(|this, _: &Open, _, cx| {
                this.open(this.level().selected, cx);
            }))
            .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
            .child(self.heading(cx))
            .child(
                // A list of its own per level: rows differ in height between levels, and each
                // level keeps its own place.
                uniform_list(
                    ("grid", depth),
                    rows,
                    cx.processor(move |this, rows: Range<usize>, window, cx| {
                        this.rows(rows, shape, window, cx)
                    }),
                )
                .track_scroll(&scroll)
                .flex_1(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::UserData;
    use std::time::Duration;

    fn item(kind: ItemKind, name: &str) -> MediaItem {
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
            user_data: UserData::default(),
            primary_image: None,
            backdrop_image: None,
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
    }

    #[test]
    fn episodes_and_libraries_get_wide_cards() {
        let movies = [item(ItemKind::Movie, "a")];
        let episodes = [item(ItemKind::Episode, "a")];
        let libraries = [item(ItemKind::Folder, "Movies")];
        assert_eq!(Shape::of(&movies, false), POSTER);
        assert_eq!(Shape::of(&episodes, false), WIDE);
        assert_eq!(Shape::of(&libraries, true), WIDE);
        // A folder further down is a folder of posters until shown otherwise.
        assert_eq!(Shape::of(&libraries, false), POSTER);
        assert_eq!(Shape::of(&[], true), POSTER);
    }

    #[test]
    fn an_episode_is_labelled_with_its_number() {
        let mut episode = item(ItemKind::Episode, "The One");
        assert_eq!(label(&episode), "The One");
        episode.index_number = Some(3);
        assert_eq!(label(&episode), "3. The One");
        let mut season = item(ItemKind::Season, "Season 2");
        season.index_number = Some(2);
        assert_eq!(label(&season), "Season 2");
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
