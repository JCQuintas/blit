//! What the server has, as a grid of posters to pick from.

use crate::{paths, server::Connection};
use domain::{ImageKind, ItemId, ItemKind, MediaItem};
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Image, ImageFormat, KeyBinding, ObjectFit,
    ScrollStrategy, Stateful, Task, UniformListScrollHandle, Window, actions, div, img, prelude::*,
    px, rgb, uniform_list,
};
use images::{ImageRequest, Images, blurhash};
use jellyfin::{ItemQuery, SortBy};
use platform::storage::FileBlobs;
use std::{collections::HashMap, future::Future, ops::Range, pin::Pin, rc::Rc, sync::Arc};

actions!(browse, [MoveLeft, MoveRight, MoveUp, MoveDown, Open]);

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
    ]);
}

// The grid's measures, in pixels before the display's scale.
const CARD_WIDTH: f32 = 150.;
/// Posters are two wide to three high.
const POSTER_HEIGHT: f32 = 225.;
/// Room for two lines of a name.
const NAME_HEIGHT: f32 = 40.;
const GAP: f32 = 16.;
const EDGE: f32 = 24.;
const ROW_HEIGHT: f32 = POSTER_HEIGHT + 6. + NAME_HEIGHT + GAP;

/// How many items are asked for at a time.
const PAGE: usize = 100;
/// How many decoded pictures stay in memory once the grid has moved on from them. A poster at
/// twice this card's size is most of a megabyte decoded; this many are about three screens.
const KEPT_PICTURES: usize = 150;

/// How many cards fit side by side in a window `width` wide.
fn columns(width: f32) -> usize {
    (((width - 2. * EDGE + GAP) / (CARD_WIDTH + GAP)).floor() as usize).max(1)
}

/// Which pictures to let go of so that `keep` stay: the ones not shown for longest.
fn stale(mut shown: Vec<(ItemId, u64)>, keep: usize) -> Vec<ItemId> {
    let excess = shown.len().saturating_sub(keep);
    shown.sort_by_key(|(_, when)| *when);
    shown.into_iter().take(excess).map(|(id, _)| id).collect()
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

type Fetching = Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>;
type Fetch = Box<dyn Fn(ImageRequest) -> Fetching>;

/// A card's picture, in its two stages.
struct Picture {
    /// The blur the server sent with the item, shown until the poster is there.
    blur: Option<Arc<Image>>,
    poster: Option<Arc<Image>>,
    /// When it was last on screen, by the grid's count of what it has shown.
    shown: u64,
    /// Dropped with the picture, which stops a fetch nobody waits for any more.
    _fetching: Task<()>,
}

/// The user picked something to play.
pub(crate) struct Play(pub MediaItem);

impl EventEmitter<Play> for Browse {}

pub(crate) struct Browse {
    connection: Connection,
    /// `None` when there is nowhere to keep pictures; `problem` says so.
    images: Option<Rc<Images<Fetch>>>,
    items: Vec<MediaItem>,
    /// How many the server says there are; `None` until it has answered.
    total: Option<usize>,
    problem: Option<String>,
    pictures: HashMap<ItemId, Picture>,
    /// Counts up with every card put on screen.
    shown: u64,
    selected: usize,
    /// As of the last render.
    columns: usize,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    loading: Task<()>,
}

impl Browse {
    pub(crate) fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        let (images, problem) = match paths::cache_dir() {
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
            items: Vec::new(),
            total: None,
            problem,
            pictures: HashMap::new(),
            shown: 0,
            selected: 0,
            columns: 1,
            scroll: UniformListScrollHandle::default(),
            focus: cx.focus_handle(),
            loading: Task::ready(()),
        };
        this.reload(cx);
        this
    }

    /// Asks the server again for everything, page by page. What is shown stays until the first
    /// page of the new answer is there.
    // ponytail: every page is fetched, one after the other, whether anyone scrolls there or
    // not. Fetch by what is on screen once a library is big enough for that to matter.
    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        let connection = self.connection.clone();
        self.loading = cx.spawn(async move |this, cx| {
            let mut start = 0;
            loop {
                let page = connection
                    .items(ItemQuery {
                        recursive: true,
                        kinds: vec![ItemKind::Movie, ItemKind::Episode],
                        sort: Some(SortBy::Name),
                        start,
                        limit: Some(PAGE),
                        ..ItemQuery::default()
                    })
                    .await;
                let more = this.update(cx, |this, cx| {
                    cx.notify();
                    match page {
                        Ok(page) => {
                            if start == 0 {
                                this.items.clear();
                                this.problem = None;
                            }
                            let got = page.items.len();
                            this.items.extend(page.items);
                            this.total = Some(page.total);
                            this.selected = this.selected.min(this.items.len().saturating_sub(1));
                            got > 0 && this.items.len() < page.total
                        }
                        Err(problem) => {
                            this.problem = Some(problem);
                            false
                        }
                    }
                });
                // Also when the grid itself is gone.
                if !more.unwrap_or(false) {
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

    /// For a scripted run: how many items there are, how many posters have arrived, which
    /// item is selected, and what went wrong if anything did.
    pub(crate) fn summary(&self) -> (usize, usize, Option<&str>, Option<&str>) {
        let posters = self
            .pictures
            .values()
            .filter(|picture| picture.poster.is_some())
            .count();
        let selected = self.items.get(self.selected).map(|item| item.name.as_str());
        (self.items.len(), posters, selected, self.problem.as_deref())
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.items.len().saturating_sub(1));
        self.scroll
            .scroll_to_item(self.selected / self.columns, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Moves the selection by `by` cards, staying where it is at either end.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let target = self.selected.saturating_add_signed(by);
        if target < self.items.len() {
            self.select(target, cx);
        }
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.items.get(index) {
            self.selected = index;
            cx.emit(Play(item.clone()));
        }
    }

    /// Makes sure the picture of the item at `index` is there or on its way, and notes that
    /// it is on screen now.
    fn want_picture(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) {
        self.shown += 1;
        let item = &self.items[index];
        if let Some(picture) = self.pictures.get_mut(&item.id) {
            picture.shown = self.shown;
            return;
        }
        let (Some(images), Some(poster)) = (self.images.clone(), &item.primary_image) else {
            return;
        };
        // A blur needs few pixels: it is scaled up, which blurs it once more.
        let blur = poster
            .blurhash
            .as_deref()
            .and_then(|hash| blurhash::bmp(hash, 16, 24))
            .map(|file| Arc::new(Image::from_bytes(ImageFormat::Bmp, file)));
        let width = (CARD_WIDTH * window.scale_factor()).ceil() as u32;
        let request = ImageRequest::new(item.id.clone(), ImageKind::Primary, &poster.tag, width);
        let id = item.id.clone();
        let fetching = cx.spawn(async move |this, cx| {
            let fetched = images.get(&request).await.and_then(|picture| {
                let format = format(&picture).ok_or("not a kind of picture this can show")?;
                Ok(Arc::new(Image::from_bytes(format, picture)))
            });
            this.update(cx, |this, cx| match fetched {
                Ok(poster) => {
                    if let Some(picture) = this.pictures.get_mut(&id) {
                        picture.poster = Some(poster);
                        cx.notify();
                    }
                }
                Err(problem) => log::warn!("a poster could not be loaded: {problem}"),
            })
            .ok();
        });
        self.pictures.insert(
            item.id.clone(),
            Picture {
                blur,
                poster: None,
                shown: self.shown,
                _fetching: fetching,
            },
        );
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
            .map(|(id, picture)| (id.clone(), picture.shown));
        for id in stale(shown.collect(), KEPT_PICTURES) {
            let Some(picture) = self.pictures.remove(&id) else {
                continue;
            };
            for image in [picture.blur, picture.poster].into_iter().flatten() {
                // What GPUI drew from, and what it decoded to draw it.
                if let Some(decoded) = image.clone().get_render_image(window, cx) {
                    cx.drop_image(decoded, Some(window));
                }
                image.remove_asset(cx);
            }
        }
    }

    fn card(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        self.want_picture(index, window, cx);
        let item = &self.items[index];
        let picture = self.pictures.get(&item.id);
        let blur = picture.and_then(|picture| picture.blur.clone());
        let poster = picture.and_then(|picture| picture.poster.clone());
        let selected = index == self.selected;
        div()
            .id(("card", index))
            .debug_selector(|| format!("card-{index}"))
            .w(px(CARD_WIDTH))
            .flex()
            .flex_col()
            .gap(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open(index, cx)))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(POSTER_HEIGHT))
                    .rounded_md()
                    .overflow_hidden()
                    .bg(rgb(0x1f2937))
                    .border_2()
                    .border_color(if selected {
                        rgb(0x60a5fa)
                    } else {
                        rgb(0x0b0f19)
                    })
                    // The poster covers the blur once it is there.
                    .children(
                        blur.filter(|_| poster.is_none()).map(|blur| {
                            img(blur).absolute().size_full().object_fit(ObjectFit::Fill)
                        }),
                    )
                    .children(poster.map(|poster| {
                        img(poster)
                            .absolute()
                            .size_full()
                            .object_fit(ObjectFit::Cover)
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
                    .child(item.name.clone()),
            )
    }

    fn rows(
        &mut self,
        rows: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let columns = self.columns;
        let rows = rows
            .map(|row| {
                let cards = (row * columns..self.items.len().min((row + 1) * columns))
                    .map(|index| self.card(index, window, cx));
                div()
                    .h(px(ROW_HEIGHT))
                    .px(px(EDGE))
                    .flex()
                    .gap(px(GAP))
                    .children(cards.collect::<Vec<_>>())
            })
            .collect();
        self.forget_old_pictures(window, cx);
        rows
    }

    /// What the line at the top says.
    fn status(&self) -> String {
        match (&self.problem, self.total) {
            (Some(problem), _) => problem.clone(),
            (None, None) => "asking the server what it has".to_owned(),
            (None, Some(0)) => "the server has no movies or episodes".to_owned(),
            (None, Some(total)) if self.items.len() < total => {
                format!("{} of {total} movies and episodes", self.items.len())
            }
            (None, Some(total)) => format!("{total} movies and episodes"),
        }
    }
}

impl Render for Browse {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.columns = columns(f32::from(window.viewport_size().width));
        let rows = self.items.len().div_ceil(self.columns);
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
            .on_action(cx.listener(|this, _: &Open, _, cx| this.open(this.selected, cx)))
            .child(
                div()
                    .flex_none()
                    .px(px(EDGE))
                    .py_3()
                    .text_sm()
                    .text_color(if self.problem.is_some() {
                        rgb(0xfca5a5)
                    } else {
                        rgb(0x9ca3af)
                    })
                    .child(self.status()),
            )
            .child(
                uniform_list(
                    "grid",
                    rows,
                    cx.processor(|this, rows: Range<usize>, window, cx| {
                        this.rows(rows, window, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .flex_1(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_cards_as_fit_and_never_none() {
        // 960 wide: 24 at either edge leaves 912, which five cards of 150 and four gaps of 16
        // fit into (814) and six do not (980).
        assert_eq!(columns(960.), 5);
        assert_eq!(columns(24. + 150. + 24.), 1);
        assert_eq!(columns(24. + 150. + 16. + 150. + 24.), 2);
        assert_eq!(columns(24. + 150. + 16. + 149. + 24.), 1);
        assert_eq!(columns(10.), 1);
        assert_eq!(columns(0.), 1);
    }

    #[test]
    fn the_pictures_not_shown_for_longest_go_first() {
        let shown = |times: &[u64]| -> Vec<(ItemId, u64)> {
            times
                .iter()
                .map(|time| (ItemId::from(format!("item-{time}").as_str()), *time))
                .collect()
        };
        let ids =
            |times: &[u64]| -> Vec<ItemId> { shown(times).into_iter().map(|(id, _)| id).collect() };
        assert_eq!(stale(shown(&[5, 1, 9, 3, 7]), 3), ids(&[1, 3]));
        assert_eq!(stale(shown(&[5, 1, 9]), 3), ids(&[]));
        assert_eq!(stale(shown(&[5, 1, 9]), 10), ids(&[]));
        assert_eq!(stale(shown(&[2, 1]), 0), ids(&[1, 2]));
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
