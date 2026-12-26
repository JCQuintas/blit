//! Everything there is to set, in one place (docs/decisions/0073): a row to each, how it
//! is set at its end, and beside the rows what the one the selection is on does. The rows
//! are in sections, whose names stand along the top, and one section shows at a time. Up
//! and down go from row to row, and up from the first onto the names; left and right
//! change the row the selection is on, or on the names go from section to section, and
//! picking a row goes on to its next: nothing here leads to a second screen.

use crate::{
    answers::Asked,
    browse,
    server::{self, Connection},
};
use app::{
    Icon, legend, pad,
    parts::{self, Edge},
    size::{self, sized},
    subtitles::{self, SubtitleBack, SubtitleEdge, SubtitleWeight},
    theme,
};
use domain::{ImageKind, ItemKind, MediaItem};
use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, FontWeight, Image, KeyBinding,
    MouseButton, NavigationDirection, ObjectFit, ScrollHandle, Task, Window, actions, black, div,
    img, prelude::*, relative, rgb, rgba,
};
use images::ImageRequest;
use std::sync::Arc;

actions!(settings, [Up, Down, Less, More, Pick, Leave, Before, After]);

const CONTEXT: &str = "Settings";

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("left", Less, context),
        KeyBinding::new("right", More, context),
        KeyBinding::new("enter", Pick, context),
        KeyBinding::new("space", Pick, context),
        KeyBinding::new("escape", Leave, context),
        KeyBinding::new("backspace", Leave, context),
        // From section to section, wherever the selection is.
        KeyBinding::new("tab", After, context),
        KeyBinding::new("shift-tab", Before, context),
        KeyBinding::new(legend::KEY, legend::ShowKeys, context),
        // A controller's buttons (`app::pad`); its ways to move are the arrows.
        KeyBinding::new("padaccept", Pick, context),
        KeyBinding::new("padback", Leave, context),
        KeyBinding::new("padrb", After, context),
        KeyBinding::new("padlb", Before, context),
    ]);
}

/// What a controller's buttons do here, and the keys, for the line that says so.
const PAD_LEGEND: [(pad::Button, &str); 3] = [
    (pad::Button::Left, "→ change"),
    (pad::Button::Accept, "next"),
    (pad::Button::Back, "back"),
];
const KEYS_LEGEND: [(&str, &str); 5] = [
    ("tab", "section"),
    ("up down", "row"),
    ("left right", "change"),
    ("enter", "next"),
    ("esc", "back"),
];

/// How far the rows stand from the window's sides, as the grid's cards do.
const EDGE: f32 = 48.;
/// How wide the rows get, and what stands beside them.
const ROWS: f32 = 640.;
const SIDE: f32 = 400.;
/// How wide the window has to be for what stands beside the rows.
const WIDE: f32 = 960.;

/// How big a way to turn a row is, to click, and how far from what it turns.
const TURN: f32 = 28.;
const TURN_GAP: f32 = 4.;

/// What the line of subtitles beside the rows says: short, to have room at the biggest step.
const SAMPLE: &str = "Is anybody there?";
/// How wide the picture under that line is asked for, in pixels: twice the plate, for a
/// display that has two to a point.
const PLATE: u32 = 800;
/// How many times as big as true to the picture it stands on that line is written: to be
/// read from across a room, on a picture a third as wide as the window.
const SAMPLE_TIMES: f32 = 1.5;

/// One thing to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Quality,
    Skips,
    GoesOn,
    Step,
    Passthrough,
    SubtitleSize,
    Colour,
    Opacity,
    Weight,
    Edge,
    Behind,
    Position,
    Size,
    Clear,
}

/// All of them, a section to a name. Few sections, each with enough in it to be worth
/// going to: what is about subtitles is on its own, and what is about neither playing
/// nor them is together.
const SECTIONS: [(&str, &[Row]); 3] = [
    (
        "Playback",
        &[
            Row::Quality,
            Row::Skips,
            Row::GoesOn,
            Row::Step,
            Row::Passthrough,
        ],
    ),
    (
        "Subtitles",
        &[
            Row::SubtitleSize,
            Row::Colour,
            Row::Opacity,
            Row::Weight,
            Row::Edge,
            Row::Behind,
            Row::Position,
        ],
    ),
    ("General", &[Row::Size, Row::Clear]),
];

/// A section by its name, and its rows.
type Section = (&'static str, Vec<Row>);

/// Those there are here: nobody is offered sound passed through where no player does it,
/// and a section with nothing in it is not named.
fn sections(passes: bool) -> Vec<Section> {
    let here = |row: &&Row| passes || **row != Row::Passthrough;
    let all = SECTIONS.iter();
    let all = all.map(|(name, rows)| (*name, rows.iter().filter(here).copied().collect()));
    all.filter(|(_, rows): &Section| !rows.is_empty()).collect()
}

/// Where the selection goes from `selected` one up: from the first row onto the sections'
/// names, which is what no row means.
fn above(selected: Option<usize>) -> Option<usize> {
    selected?.checked_sub(1)
}

/// And one down, among `count` rows: from the names to the first row.
fn below(selected: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(selected.map_or(0, |at| (at + 1).min(last)))
}

impl Row {
    fn label(self) -> &'static str {
        match self {
            Self::Quality => "Video quality",
            Self::Skips => "Skip intros and credits",
            Self::GoesOn => "Play the next episode",
            Self::Step => "Jump back and forward",
            Self::Passthrough => "Pass surround sound through",
            Self::SubtitleSize => "Size",
            Self::Colour => "Colour",
            Self::Opacity => "Opacity",
            Self::Weight => "Weight",
            Self::Edge => "Edge",
            Self::Behind => "Background",
            Self::Position => "Position",
            Self::Size => "Size of everything",
            Self::Clear => "Clear what is kept",
        }
    }

    /// What it does, for beside the rows while the selection is on it.
    fn says(self) -> &'static str {
        match self {
            Self::Quality => {
                "The biggest picture a video plays at: 4K, 1080p (Full HD), 720p (HD) or 480p. \
                 The server makes a bigger one smaller, which costs it work. Original plays \
                 every file as it is."
            }
            Self::Skips => {
                "Goes past intros, recaps and credits without asking, where the server knows \
                 of them. Off, a button offers to skip each."
            }
            Self::GoesOn => {
                "At the end of an episode the next one starts by itself. Off, the episode \
                 stays at its end and the next one waits to be asked for."
            }
            Self::Step => {
                "How far left and right go in what plays, and a controller's ways to move."
            }
            Self::Passthrough => {
                "Hands Dolby and DTS sound to the audio device as it is, for a receiver or a \
                 sound bar to decode. Leave it off for headphones and plain speakers."
            }
            Self::SubtitleSize => {
                "How big subtitles are written. They go with the size of everything until \
                 they are set here."
            }
            Self::Colour => "What subtitles are written in.",
            Self::Opacity => {
                "How much of the letters there is. Less lets the picture through them, for a \
                 dark room they are too bright in."
            }
            Self::Weight => "How heavy the letters are.",
            Self::Edge => "What is around the letters, to tell them from the picture.",
            Self::Behind => "What is behind the words, where the picture is too bright for them.",
            Self::Position => {
                "How high the lines stand. Higher keeps them on a screen that cuts its bottom \
                 off, and out of the black under a picture wider than the screen."
            }
            Self::Size => {
                "How big everything is drawn: bigger for a television across the room. \
                 Nothing gets bigger than the window has room for."
            }
            Self::Clear => {
                "Takes away the pictures and the server's answers kept on this device to \
                 start quicker. Everything is fetched again when it is needed. Nothing that \
                 was set here is lost, and nobody is signed out."
            }
        }
    }

    /// Whether it is about how subtitles look: a line of them stands beside it.
    fn of_subtitles(self) -> bool {
        matches!(
            self,
            Self::SubtitleSize
                | Self::Colour
                | Self::Opacity
                | Self::Weight
                | Self::Edge
                | Self::Behind
                | Self::Position
        )
    }

    /// What a run names it by.
    fn name(self) -> &'static str {
        match self {
            Self::Quality => "set-quality",
            Self::Skips => "set-skips",
            Self::GoesOn => "set-goes-on",
            Self::Step => "set-step",
            Self::Passthrough => "set-passthrough",
            Self::SubtitleSize => "set-subtitle-size",
            Self::Colour => "set-colour",
            Self::Opacity => "set-opacity",
            Self::Weight => "set-weight",
            Self::Edge => "set-edge",
            Self::Behind => "set-behind",
            Self::Position => "set-position",
            Self::Size => "set-size",
            Self::Clear => "set-clear",
        }
    }
}

/// How a row is set, as its end shows it.
#[derive(Debug, PartialEq)]
enum Set {
    Switch(bool),
    /// One of `size::STEPS`.
    Steps(usize),
    /// One of several, by its name, and whether there is one before it and one after it.
    Turn(String, bool, bool),
    /// Nothing is set: picking it does something. What it says there.
    Does(&'static str),
}

/// The place one on from `at` among `count`, or one back, and no further than either end;
/// with no way said, the next, and the first after the last: for one press that goes
/// through them all.
fn moved(at: usize, count: usize, way: Option<bool>) -> usize {
    match way {
        Some(true) => (at + 1).min(count.saturating_sub(1)),
        Some(false) => at.saturating_sub(1),
        None => (at + 1) % count.max(1),
    }
}

/// How a row of several that go from least to most is set: by the name of `of` among
/// `all`, with a way back and a way on only where there is one.
fn ended<T: Copy + PartialEq>(all: &[(T, &'static str)], of: T) -> Set {
    let at = all.iter().position(|(one, _)| *one == of).unwrap_or(0);
    Set::Turn(all[at].1.to_owned(), at > 0, at + 1 < all.len())
}

/// The one of `all` beside `of`, as [`moved`] goes.
fn stepped<T: Copy + PartialEq>(all: &[(T, &'static str)], of: T, way: Option<bool>) -> T {
    let at = all.iter().position(|(one, _)| *one == of).unwrap_or(0);
    all[moved(at, all.len(), way)].0
}

/// The picture of `item` that goes across: its backdrop, or a still of an episode.
fn across(item: &MediaItem) -> Option<ImageRequest> {
    let still = (item.kind == ItemKind::Episode).then_some(item.primary_image.as_ref());
    let backdrop = item.backdrop_image.as_ref();
    let (image, kind) = backdrop
        .map(|image| (image, ImageKind::Backdrop))
        .or(still.flatten().map(|image| (image, ImageKind::Primary)))?;
    let (item, tag) = (image.item.clone(), image.tag.clone());
    Some(ImageRequest::new(item, kind, tag, PLATE))
}

/// The screen was left.
pub(crate) struct Left;

impl EventEmitter<Left> for Settings {}

pub(crate) struct Settings {
    connection: Connection,
    focus: FocusHandle,
    sections: Vec<Section>,
    /// Which of them shows.
    section: usize,
    /// The row of it the selection is on. On none, it is on the sections' names.
    selected: Option<usize>,
    scroll: ScrollHandle,
    /// What is kept was taken away since this was opened.
    cleared: bool,
    clearing: Task<()>,
    /// A picture of the user's own for the line of subtitles to stand on, once it is there:
    /// what subtitles are for is to be read on a picture.
    plate: Option<Arc<Image>>,
    _plating: Task<()>,
}

impl Settings {
    pub(crate) fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            sections: sections(app::passes_sound()),
            section: 0,
            selected: Some(0),
            scroll: ScrollHandle::new(),
            cleared: false,
            clearing: Task::ready(()),
            plate: None,
            _plating: Self::plating(&connection, cx),
            connection,
        }
    }

    /// Fetches the picture the line of subtitles stands on: the first that goes across of
    /// what home shows, which is kept from when home was shown. Without one the line
    /// stands on a plate of the screen's own.
    fn plating(connection: &Connection, cx: &mut Context<Self>) -> Task<()> {
        let images = browse::pictures(connection, cx);
        let (kept, connection) = (connection.kept(Asked::home()), connection.clone());
        cx.spawn(async move |this, cx| {
            let Ok(images) = images else {
                return;
            };
            let shelves = match kept.await {
                Some(shelves) => shelves,
                None => connection.home().await.unwrap_or_default(),
            };
            let all = shelves.iter().flat_map(|(_, items)| items);
            let Some(request) = all.filter_map(across).next() else {
                return;
            };
            let fetched = images.get(&request).await.and_then(|picture| {
                let format =
                    browse::format(&picture).ok_or("not a kind of picture this can show")?;
                Ok(Arc::new(Image::from_bytes(format, picture)))
            });
            match fetched {
                Ok(plate) => {
                    let _ = this.update(cx, |this, cx| {
                        this.plate = Some(plate);
                        cx.notify();
                    });
                }
                // The line stands on the plate there was.
                Err(problem) => {
                    log::warn!("a picture for the subtitles could not be loaded: {problem}")
                }
            }
        })
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The rows of the section that shows.
    fn rows(&self) -> &[Row] {
        &self.sections[self.section].1
    }

    /// The row the selection is on, unless it is on the sections' names.
    fn row(&self) -> Option<Row> {
        self.selected.and_then(|at| self.rows().get(at).copied())
    }

    /// What a scripted run says of the screen: which section shows, which row the
    /// selection is on, and how that is set.
    pub(crate) fn said(&self, cx: &App) -> String {
        let section = self.sections[self.section].0;
        let Some(row) = self.row() else {
            return format!("section={section:?} keys=sections");
        };
        let set = match self.set(row, cx) {
            Set::Switch(on) => if on { "on" } else { "off" }.to_owned(),
            Set::Steps(at) => at.to_string(),
            Set::Turn(name, ..) => name,
            Set::Does(word) => word.to_owned(),
        };
        format!("section={section:?} setting={:?} set={set:?}", row.label())
    }

    fn set(&self, row: Row, cx: &App) -> Set {
        let connection = &self.connection;
        let look = subtitles::picked(cx);
        // The looks go round: there is always one either way.
        let round = |name: &str| Set::Turn(name.to_owned(), true, true);
        match row {
            Row::Quality => {
                // Listed the highest first: more is to the right.
                let (mut names, at) = connection.qualities();
                let last = names.len().saturating_sub(1);
                Set::Turn(names.swap_remove(at), at < last, at > 0)
            }
            Row::Skips => Set::Switch(connection.skips()),
            Row::GoesOn => Set::Switch(connection.goes_on()),
            Row::Step => {
                let (step, steps) = (connection.step(), server::STEPS);
                let at = steps.iter().position(|one| *one == step).unwrap_or(0);
                Set::Turn(format!("{step} seconds"), at > 0, at + 1 < steps.len())
            }
            Row::Passthrough => Set::Switch(connection.passthrough()),
            Row::SubtitleSize => Set::Steps(size::picked(cx).subtitles()),
            Row::Colour => round(subtitles::name(&subtitles::COLOURS, look.colour)),
            // More to the right, and no further than all of them or the top.
            Row::Opacity => ended(&subtitles::OPACITIES, look.opacity),
            Row::Weight => round(subtitles::name(&subtitles::WEIGHTS, look.weight)),
            Row::Edge => round(subtitles::name(&subtitles::EDGES, look.edge)),
            Row::Behind => round(subtitles::name(&subtitles::BACKS, look.back)),
            Row::Position => ended(&subtitles::POSITIONS, look.position),
            Row::Size => Set::Steps(size::picked(cx).screen()),
            Row::Clear if self.cleared => Set::Does("Cleared"),
            Row::Clear => Set::Does("Pictures and answers"),
        }
    }

    /// Sets `row` one on (`Some(true)`) or one back, or, picked with no way said, to its
    /// next.
    fn change(&mut self, row: Row, way: Option<bool>, cx: &mut Context<Self>) {
        let connection = &self.connection;
        // A switch is on to the right and off to the left, and the other when picked.
        let switched = |on: bool| way.unwrap_or(!on);
        match row {
            Row::Quality => {
                let (names, at) = connection.qualities();
                let last = names.len().saturating_sub(1);
                connection.set_quality(last - moved(last - at, names.len(), way));
            }
            Row::Skips => connection.set_skips(switched(connection.skips())),
            Row::GoesOn => connection.set_goes_on(switched(connection.goes_on())),
            Row::Step => {
                let steps = server::STEPS;
                let at = steps.iter().position(|one| *one == connection.step());
                connection.set_step(steps[moved(at.unwrap_or(0), steps.len(), way)]);
            }
            Row::Passthrough => connection.set_passthrough(switched(connection.passthrough())),
            Row::SubtitleSize => {
                let at = size::picked(cx).subtitles();
                size::pick_subtitles(Some(moved(at, size::STEPS, way)), cx);
            }
            Row::Colour | Row::Opacity | Row::Weight | Row::Edge | Row::Behind | Row::Position => {
                let (mut look, on) = (subtitles::picked(cx), way.unwrap_or(true));
                match row {
                    Row::Colour => {
                        look.colour = subtitles::beside(&subtitles::COLOURS, look.colour, on);
                    }
                    Row::Opacity => {
                        look.opacity = stepped(&subtitles::OPACITIES, look.opacity, way);
                    }
                    Row::Weight => {
                        look.weight = subtitles::beside(&subtitles::WEIGHTS, look.weight, on);
                    }
                    Row::Edge => look.edge = subtitles::beside(&subtitles::EDGES, look.edge, on),
                    Row::Position => {
                        look.position = stepped(&subtitles::POSITIONS, look.position, way);
                    }
                    _ => look.back = subtitles::beside(&subtitles::BACKS, look.back, on),
                }
                subtitles::pick(look, cx);
            }
            Row::Size => {
                let at = size::picked(cx).screen();
                size::pick_screen(moved(at, size::STEPS, way), cx);
            }
            // Not by going back from it.
            Row::Clear if way != Some(false) => {
                let clearing = connection.clear_kept();
                self.clearing = cx.spawn(async move |this, cx| {
                    clearing.await;
                    let _ = this.update(cx, |this, cx| {
                        this.cleared = true;
                        cx.notify();
                    });
                });
            }
            Row::Clear => {}
        }
        // Into view again: what was set may be how big everything is.
        self.select(self.selected, cx);
    }

    /// The selection goes to the row at `index` of the section that shows, which is
    /// brought into view, or with none onto the sections' names.
    fn select(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let last = self.rows().len().saturating_sub(1);
        self.selected = index.map(|at| at.min(last));
        // The last row comes with what stands under it.
        let child = self.selected.map_or(0, |at| at + usize::from(at == last));
        self.scroll.scroll_to_item(child);
        cx.notify();
    }

    /// The pointer came over the row at `index`: the selection is where it is, and nothing
    /// moves under it.
    fn point(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.selected != Some(index) {
            self.selected = Some(index);
            cx.notify();
        }
    }

    /// Shows the section at `index`. The selection stays on the names if it was there,
    /// and is on the section's first row otherwise.
    fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        self.section = index.min(self.sections.len().saturating_sub(1));
        self.select(self.selected.map(|_| 0), cx);
    }

    /// Shows the section after the one that shows, or the one before it, and round.
    fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        let count = self.sections.len();
        let by = if on { 1 } else { count - 1 };
        self.show((self.section + by) % count, cx);
    }

    /// Left or right was pressed: on a row that sets it, on the names it goes to the
    /// section beside, and no further than the first and the last.
    fn sideways(&mut self, on: bool, cx: &mut Context<Self>) {
        match self.row() {
            Some(row) => self.change(row, Some(on), cx),
            None if on => self.show(self.section + 1, cx),
            None => self.show(self.section.saturating_sub(1), cx),
        }
    }

    /// The row's end: how it is set, and what to click to set it.
    fn end(&self, index: usize, row: Row, cx: &mut Context<Self>) -> AnyElement {
        let on = Some(index) == self.selected;
        let lit = if on { theme::TEXT } else { theme::TEXT_QUIET };
        // How every row is set ends at one line; the way to turn one on stands after it.
        let after = TURN + TURN_GAP;
        match self.set(row, cx) {
            Set::Switch(is) => parts::switch(is).mr(sized(after)).into_any_element(),
            Set::Steps(at) => {
                let pick = cx.listener(move |this, step: &usize, _, cx| {
                    this.point(index, cx);
                    match row {
                        Row::Size => size::pick_screen(*step, cx),
                        _ => size::pick_subtitles(Some(*step), cx),
                    }
                });
                size::steps(row.name(), at, pick)
                    .mr(sized(after))
                    .into_any_element()
            }
            // The ways to turn it show on the row the selection is on, each only where
            // there is somewhere to go.
            Set::Turn(name, back, forth) => {
                let arrow = |id: &'static str, icon: Icon, forward: bool, there: bool| {
                    div()
                        .id((id, index))
                        .flex_none()
                        .size(sized(TURN))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .when(on && there, |arrow| {
                            arrow
                                .cursor_pointer()
                                .hover(|style| style.bg(rgba(theme::ON_PICTURE_HOVER)))
                                .active(|style| style.bg(rgba(theme::ON_PICTURE_PRESSED)))
                                .child(icon.sized(14., theme::TEXT))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.change(row, Some(forward), cx);
                                }))
                        })
                };
                div()
                    .flex()
                    .items_center()
                    .gap(sized(TURN_GAP))
                    .child(arrow("less", Icon::Back, false, back))
                    .child(div().text_color(rgb(lit)).child(name))
                    .child(arrow("more", Icon::Forth, true, forth))
                    .into_any_element()
            }
            Set::Does(word) => div()
                .flex()
                .items_center()
                .gap(sized(TURN_GAP))
                .text_color(rgb(lit))
                .child(word)
                .child(
                    div()
                        .flex_none()
                        .size(sized(TURN))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if self.cleared {
                            Icon::Check.sized(16., theme::VOLT)
                        } else {
                            Icon::Forth.sized(14., lit)
                        }),
                )
                .into_any_element(),
        }
    }

    /// A line of subtitles as they will be drawn, over a picture: each step as much bigger
    /// than the last as it is on what plays.
    fn sample(&self, cx: &App) -> gpui::Div {
        let (look, sizes) = (subtitles::picked(cx), size::picked(cx));
        let [red, green, blue] = look.colour.rgb();
        let colour = rgba(u32::from_be_bytes([red, green, blue, look.opacity.alpha()]));
        let weight = match look.weight {
            SubtitleWeight::Regular => FontWeight::NORMAL,
            SubtitleWeight::Bold => FontWeight::BOLD,
        };
        // A twentieth of the picture's height before the step (`app::size`).
        let high = SIDE * 9. / 16.;
        let points = high / 20. * SAMPLE_TIMES * sizes.subtitle_scale();
        // GPUI draws no line around letters: the same words in black behind them, a
        // little off each way, or off one way for a shadow.
        let off = points / 14.;
        let around: &[(f32, f32)] = match look.edge {
            SubtitleEdge::Outline => &[
                (-1., -1.),
                (0., -1.),
                (1., -1.),
                (-1., 0.),
                (1., 0.),
                (-1., 1.),
                (0., 1.),
                (1., 1.),
            ],
            SubtitleEdge::Shadow => &[(1., 1.)],
            SubtitleEdge::None => &[],
        };
        let pad = points / 3.;
        let words = div()
            .relative()
            .px(sized(pad))
            .rounded(sized(2.))
            .text_size(sized(points))
            .font_weight(weight)
            .when(look.back == SubtitleBack::Dim, |words| {
                words.bg(rgba(theme::SHADE))
            })
            .when(look.back == SubtitleBack::Black, |words| words.bg(black()))
            .children(around.iter().map(|(x, y)| {
                div()
                    .absolute()
                    .left(sized(pad + x * off))
                    .top(sized(y * off))
                    .text_color(black())
                    .child(SAMPLE)
            }))
            .child(div().relative().text_color(colour).child(SAMPLE));
        // As far up from the bottom as on what plays: a little by themselves, and what
        // was asked for more.
        let up = high * (0.08 + look.position.raised());
        div()
            .debug_selector(|| "subtitle-sample".to_owned())
            .relative()
            .w_full()
            .h(sized(high))
            .mb(sized(12.))
            .pb(sized(up))
            .rounded(sized(12.))
            .overflow_hidden()
            .flex()
            .items_end()
            .justify_center()
            .bg(parts::scrim(
                Edge::Bottom,
                rgb(theme::SHELF),
                rgb(theme::PRESSED),
            ))
            .children(self.plate.clone().map(|plate| {
                img(plate)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(sized(12.))
                    .object_fit(ObjectFit::Cover)
            }))
            .child(words)
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = f32::from(window.viewport_size().width) / size::times(window) >= WIDE;
        let selected = self.row();
        let head = div()
            .flex_none()
            .pt(sized(28.))
            .pb(sized(10.))
            // The way back stands in the edge, so that the name begins where the rows do.
            .pl(sized(EDGE - 44.))
            .pr(sized(EDGE))
            .flex()
            .items_center()
            .gap(sized(4.))
            .child(
                parts::sign("back", Icon::Back, 40.)
                    .debug_selector(|| "back".to_owned())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Left))),
            )
            .child(parts::title("Settings", 40.));
        // The sections by name, as the bar has the libraries: the line is around the one
        // that shows while the selection is on the names.
        let names = self.sections.iter().enumerate().map(|(at, (name, _))| {
            let on = at == self.section;
            let place = parts::place(("section", at), *name, on)
                .debug_selector(move || format!("section-{at}"))
                .on_click(cx.listener(move |this, _, _, cx| this.show(at, cx)));
            parts::ringed(place, on && selected.is_none(), 8.)
        });
        let names: Vec<_> = names.collect();
        // A controller's two upper buttons go from one to the next from anywhere.
        let bumpers = [pad::Button::LeftBumper, pad::Button::RightBumper];
        let bumpers = bumpers
            .into_iter()
            .filter_map(|button| legend::press(button, cx));
        let names = div()
            .flex_none()
            .pl(sized(EDGE - 12.))
            .pr(sized(EDGE))
            .pb(sized(16.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(sized(4.))
            .children(names)
            .child(div().pl(sized(8.)).flex().gap(sized(6.)).children(bumpers));
        let mut list = Vec::new();
        for (at, row) in self.rows().iter().copied().enumerate() {
            let on = Some(at) == self.selected;
            // Without room beside the rows, what the row does is said under its name.
            let says = (on && !wide).then(|| {
                div()
                    .text_size(sized(13.))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(relative(1.4))
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(row.says())
            });
            let end = self.end(at, row, cx);
            list.push(
                parts::row(("setting", at), on)
                    .debug_selector(move || row.name().to_owned())
                    .min_h(sized(48.))
                    .text_size(sized(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(row.label())
                            .children(says),
                    )
                    .child(parts::row_end().child(end))
                    // The selection is where the pointer is: one row is lit, not two.
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        if *over {
                            this.point(at, cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.point(at, cx);
                        this.change(row, None, cx);
                    }))
                    .into_any_element(),
            );
        }
        // Whose settings these are, and of what: under what is about neither playing nor
        // subtitles.
        if self.rows().contains(&Row::Clear) {
            let (server, user) = self.connection.who();
            let version = env!("CARGO_PKG_VERSION");
            list.push(
                div()
                    .px(sized(12.))
                    .pt(sized(24.))
                    .text_size(sized(13.))
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(format!("Blitfin {version} · {user} on {server}"))
                    .into_any_element(),
            );
        }
        let list = div()
            .id("settings")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pl(sized(EDGE - 12.))
            .pr(sized(if wide { 12. } else { EDGE - 12. }))
            .pb(sized(24.))
            .flex()
            .flex_col()
            .children(list);
        let of_subtitles = self.rows().iter().any(|row| row.of_subtitles());
        let side = wide.then(|| {
            div()
                .flex_none()
                .w(sized(SIDE + EDGE))
                .pr(sized(EDGE))
                .flex()
                .flex_col()
                .gap(sized(6.))
                .debug_selector(|| "says".to_owned())
                // The line of subtitles stands beside all that is about them.
                .children(of_subtitles.then(|| self.sample(cx)))
                .children(selected.map(|row| {
                    div()
                        .text_size(sized(17.))
                        .font_weight(FontWeight::BOLD)
                        .child(row.label())
                }))
                .children(selected.map(|row| {
                    div()
                        .text_size(sized(15.))
                        .line_height(relative(1.5))
                        .text_color(rgb(theme::TEXT_QUIET))
                        .child(row.says())
                }))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::TEXT))
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Up, _, cx| {
                this.select(above(this.selected), cx);
            }))
            .on_action(cx.listener(|this, _: &Down, _, cx| {
                this.select(below(this.selected, this.rows().len()), cx);
            }))
            .on_action(cx.listener(|this, _: &Less, _, cx| this.sideways(false, cx)))
            .on_action(cx.listener(|this, _: &More, _, cx| this.sideways(true, cx)))
            .on_action(cx.listener(|this, _: &Before, _, cx| this.turn(false, cx)))
            .on_action(cx.listener(|this, _: &After, _, cx| this.turn(true, cx)))
            // Picked on the names, the selection goes into the section.
            .on_action(cx.listener(|this, _: &Pick, _, cx| match this.row() {
                Some(row) => this.change(row, None, cx),
                None => this.select(Some(0), cx),
            }))
            .on_action(cx.listener(|_, _: &Leave, _, cx| cx.emit(Left)))
            .on_action(cx.listener(|this, _: &legend::ShowKeys, _, cx| {
                legend::toggle_keys(cx);
                // The line takes room from the rows.
                this.select(this.selected, cx);
            }))
            // A pointer's button for going back is the key for it.
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|_, _, _, cx| cx.emit(Left)),
            )
            .child(head)
            .child(names)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(sized(36.))
                    .child(
                        app::scrollbar::beside(list, "settings-bar", &self.scroll)
                            .max_w(sized(ROWS + EDGE)),
                    )
                    .children(side),
            )
            .children(legend::line(&PAD_LEGEND, &KEYS_LEGEND, cx).map(|line| {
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
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_set_one_on_or_back_and_goes_round_only_when_picked() {
        assert_eq!(moved(0, 4, Some(true)), 1);
        assert_eq!(moved(3, 4, Some(true)), 3, "no further than the last");
        assert_eq!(moved(0, 4, Some(false)), 0, "nor than the first");
        assert_eq!(moved(3, 4, None), 0, "picked, the first follows the last");
        assert_eq!(moved(0, 0, None), 0);
    }

    #[test]
    fn every_row_is_in_a_section_and_says_what_it_does() {
        let all = sections(true);
        let names: Vec<&str> = all.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["Playback", "Subtitles", "General"]);
        let rows: Vec<Row> = all.iter().flat_map(|(_, rows)| rows.clone()).collect();
        assert_eq!(rows.len(), 14);
        for row in &rows {
            assert!(
                !row.label().is_empty() && row.says().ends_with('.'),
                "{row:?}"
            );
        }
        // No two go by one name: a run finds each by its own.
        let mut names: Vec<&str> = rows.iter().map(|row| row.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), rows.len());
        // What is about subtitles is in a section of its own, and nothing else is there.
        let of_subtitles = &all[1].1;
        assert!(of_subtitles.iter().all(|row| row.of_subtitles()));
        let elsewhere = rows.iter().filter(|row| !of_subtitles.contains(row));
        assert_eq!(elsewhere.filter(|row| row.of_subtitles()).count(), 0);
        // Where no player passes sound through, nobody is offered it.
        let fewer = sections(false);
        assert_eq!(fewer.len(), all.len());
        assert_eq!(fewer[0].1.len(), all[0].1.len() - 1);
        assert!(!fewer[0].1.contains(&Row::Passthrough));
    }

    #[test]
    fn a_row_from_least_to_most_stops_at_its_ends() {
        use subtitles::{POSITIONS, SubtitlePosition as Position};
        assert_eq!(
            ended(&POSITIONS, Position::Bottom),
            Set::Turn("Bottom".to_owned(), false, true)
        );
        assert_eq!(
            ended(&POSITIONS, Position::High),
            Set::Turn("High".to_owned(), true, false)
        );
        assert_eq!(
            stepped(&POSITIONS, Position::Bottom, Some(true)),
            Position::Raised
        );
        assert_eq!(
            stepped(&POSITIONS, Position::High, Some(true)),
            Position::High
        );
        assert_eq!(
            stepped(&POSITIONS, Position::Bottom, Some(false)),
            Position::Bottom
        );
        // Picked, the first follows the last.
        assert_eq!(stepped(&POSITIONS, Position::High, None), Position::Bottom);
        // More of the letters is to the right, and all of them the end of it.
        let all = subtitles::SubtitleOpacity::Full;
        assert_eq!(
            ended(&subtitles::OPACITIES, all),
            Set::Turn("100%".to_owned(), true, false)
        );
    }

    #[test]
    fn up_from_the_first_row_is_on_the_names_and_down_from_them_the_first_row() {
        assert_eq!(above(Some(2)), Some(1));
        assert_eq!(above(Some(0)), None, "onto the names");
        assert_eq!(above(None), None, "and no further");
        assert_eq!(below(None, 4), Some(0));
        assert_eq!(below(Some(0), 4), Some(1));
        assert_eq!(below(Some(3), 4), Some(3), "no further than the last");
        assert_eq!(below(None, 0), None);
    }
}
