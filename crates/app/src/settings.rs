//! Everything there is to set, in one place (docs/decisions/0073, 0077): a row to each,
//! how it is set at its end, and beside the rows what the one the selection is on does.
//! The rows are in sections, whose names stand along the top, and one section shows at a
//! time. Up and down go from row to row, and up from the first onto the names; left and
//! right change the row the selection is on, or on the names go from section to section.
//! In a narrow window, a phone held upright, the names are a bar along the bottom, a
//! sign over each (docs/decisions/0087): past the last row as well as before the first.
//!
//! A row of several lists them all to pick from, for a pointer and for the keys; a
//! controller goes through them where they stand, one press to the next.
//!
//! A program says what its rows are ([`Section`], [`Row`]). What both programs have is
//! here: how subtitles look ([`subtitle_section`]) and how big everything is drawn
//! ([`size_row`]).

use crate::{
    Icon, legend, pad,
    parts::{self, Edge},
    size::{self, sized},
    subtitles::{self, Part, SubtitleBack, SubtitleEdge, SubtitleWeight},
    theme,
};
use gpui::{
    Anchor, AnyElement, App, Context, EventEmitter, FocusHandle, FontWeight, Image, ImageFormat,
    KeyBinding, MouseButton, NavigationDirection, ObjectFit, ScrollHandle, Window, actions,
    anchored, black, deferred, div, img, prelude::*, px, relative, rgb, rgba,
};
use std::{rc::Rc, sync::Arc};

actions!(settings, [Up, Down, Less, More, Pick, Leave, Before, After]);

const CONTEXT: &str = "Settings";

pub fn bind_keys(cx: &mut App) {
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
    ("enter", "choose"),
    ("esc", "back"),
];

/// How far the rows stand from the window's sides, as the grid's cards do.
const EDGE: f32 = 48.;
/// How far a row's words stand in from where the row begins: its own padding.
const INSET: f32 = 12.;
/// How wide the rows get, and what stands beside them.
const ROWS: f32 = 640.;
const SIDE: f32 = 400.;
/// How wide the window has to be for what stands beside the rows.
const WIDE: f32 = 960.;
/// How high a window without that room has to be for the line of subtitles over the rows:
/// a phone held upright, not one held wide.
const TALL: f32 = 600.;
/// How high the names are as a bar along the bottom of a narrow window: Blitfin's there.
const TABS: f32 = 56.;

/// How big a way to turn a row is, to click, and how far from what it turns.
const TURN: f32 = 28.;
const TURN_GAP: f32 = 4.;
/// How wide a letter of what a row is set to is taken to be, in points: the ways to turn
/// a row stand as far apart as its longest name needs, and so stay where they are.
const LETTER: f32 = 9.5;

/// What the line of subtitles beside the rows says: short, to have room at the biggest step.
const SAMPLE: &str = "Is anybody there?";
/// How many times as big as true to the picture it stands on that line is written: to be
/// read from across a room, on a picture a third as wide as the window.
const SAMPLE_TIMES: f32 = 1.5;
/// How wide the picture under that line is worth asking for, in pixels: twice the plate,
/// for a display that has two to a point.
pub const PLATE: u32 = (SIDE * 2.) as u32;
/// The picture the line stands on until a program has one of the user's own, and where it
/// has none to have: made up, as the design page's are (`design/art.js`, "Kilometer
/// Zero"), a bright sky over a dark road with a white line down it, where the words stand.
const SAMPLE_PICTURE: &[u8] = include_bytes!("../pictures/sample.jpg");

type Is<T> = Rc<dyn Fn(&App) -> T>;
type Sets<T> = Rc<dyn Fn(T, &mut App)>;

/// How a row is set, and how to set it.
#[derive(Clone)]
enum How {
    /// On or off.
    Switch(Is<bool>, Sets<bool>),
    /// One of `size::STEPS`.
    Steps(Is<usize>, Sets<usize>),
    /// One of several: their names in the order they are listed and which it is, and
    /// what sets it to the one at a place among them.
    Several {
        all: Is<(Vec<String>, usize)>,
        set: Sets<usize>,
        /// Going on from the last comes to the first: they are not from less to more.
        round: bool,
        /// The first listed is the most, so going on is towards it.
        most_first: bool,
    },
    /// Nothing is set: picking it does something. What it says there, and whether that
    /// was done.
    Does(Is<(&'static str, bool)>, Rc<dyn Fn(&mut App)>),
}

/// One thing to set.
#[derive(Clone)]
pub struct Row {
    /// What a run names it by.
    name: &'static str,
    label: &'static str,
    /// What it does, for beside the rows while the selection is on it.
    says: &'static str,
    how: How,
}

impl Row {
    fn new(name: &'static str, label: &'static str, says: &'static str, how: How) -> Self {
        Self {
            name,
            label,
            says,
            how,
        }
    }

    /// A switch: `is` says whether it is on, `set` puts it on or off.
    pub fn switch(
        name: &'static str,
        label: &'static str,
        says: &'static str,
        is: impl Fn(&App) -> bool + 'static,
        set: impl Fn(bool, &mut App) + 'static,
    ) -> Self {
        Self::new(name, label, says, How::Switch(Rc::new(is), Rc::new(set)))
    }

    /// One of the six steps (`size::STEPS`).
    pub fn steps(
        name: &'static str,
        label: &'static str,
        says: &'static str,
        at: impl Fn(&App) -> usize + 'static,
        set: impl Fn(usize, &mut App) + 'static,
    ) -> Self {
        Self::new(name, label, says, How::Steps(Rc::new(at), Rc::new(set)))
    }

    /// One of several, from least to most: `all` names them in the order they are listed
    /// and says which it is, `set` sets it to the one at a place among them.
    pub fn several(
        name: &'static str,
        label: &'static str,
        says: &'static str,
        all: impl Fn(&App) -> (Vec<String>, usize) + 'static,
        set: impl Fn(usize, &mut App) + 'static,
    ) -> Self {
        let how = How::Several {
            all: Rc::new(all),
            set: Rc::new(set),
            round: false,
            most_first: false,
        };
        Self::new(name, label, says, how)
    }

    /// They are not from less to more: going on from the last comes to the first.
    pub fn round(mut self) -> Self {
        if let How::Several { round, .. } = &mut self.how {
            *round = true;
        }
        self
    }

    /// The first listed is the most.
    pub fn most_first(mut self) -> Self {
        if let How::Several { most_first, .. } = &mut self.how {
            *most_first = true;
        }
        self
    }

    /// Something to do: `said` is what stands at its end and whether it was done.
    pub fn does(
        name: &'static str,
        label: &'static str,
        says: &'static str,
        said: impl Fn(&App) -> (&'static str, bool) + 'static,
        does: impl Fn(&mut App) + 'static,
    ) -> Self {
        Self::new(name, label, says, How::Does(Rc::new(said), Rc::new(does)))
    }

    /// The name, what it is called on the screen, and what it says it does.
    pub fn words(&self) -> (&'static str, &'static str, &'static str) {
        (self.name, self.label, self.says)
    }
}

/// Some rows under one name. Few sections, each with enough in it to be worth going to.
pub struct Section {
    name: &'static str,
    /// What stands over its name where the names are a bar along the bottom.
    sign: Icon,
    rows: Vec<Row>,
    /// Said under the rows: whose settings these are, and of what.
    under: Option<String>,
    /// A line of subtitles stands beside the rows: they are about how subtitles look.
    sample: bool,
}

impl Section {
    pub fn new(name: &'static str, sign: Icon, rows: Vec<Row>) -> Self {
        Self {
            name,
            sign,
            rows,
            under: None,
            sample: false,
        }
    }

    /// With `line` under its rows.
    pub fn under(mut self, line: String) -> Self {
        self.under = Some(line);
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
}

/// How subtitles look, which both programs have: how big, and each part of the look
/// (docs/decisions/0069, 0076), with a line of them beside the rows.
pub fn subtitle_section() -> Section {
    let mut rows = vec![Row::steps(
        "set-subtitle-size",
        "Size",
        "How big subtitles are written. They go with the size of everything until they are \
         set here.",
        |cx| size::picked(cx).subtitles(),
        |step, cx| size::pick_subtitles(Some(step), cx),
    )];
    rows.extend(Part::ALL.map(|part| {
        let (name, says) = match part {
            Part::Colour => ("set-colour", "What subtitles are written in."),
            Part::Opacity => (
                "set-opacity",
                "How much of the letters there is. Less lets the picture through them, for a \
                 dark room they are too bright in.",
            ),
            Part::Weight => ("set-weight", "How heavy the letters are."),
            Part::Edge => (
                "set-edge",
                "What is around the letters, to tell them from the picture.",
            ),
            Part::EdgeColour => (
                "set-edge-colour",
                "The colour of the line around the letters, or of their shadow.",
            ),
            Part::Back => (
                "set-behind",
                "What is behind the words, where the picture is too bright for them.",
            ),
            Part::Position => (
                "set-position",
                "How high the lines stand. Higher keeps them on a screen that cuts its bottom \
                 off, and out of the black under a picture wider than the screen.",
            ),
        };
        let all = move |cx: &App| {
            let names = part.names().into_iter().map(str::to_owned).collect();
            (names, part.at(subtitles::picked(cx)))
        };
        let set = move |at, cx: &mut App| {
            let mut look = subtitles::picked(cx);
            part.put(&mut look, at);
            subtitles::pick(look, cx);
        };
        let row = Row::several(name, part.name(), says, all, set);
        if part.ends() { row } else { row.round() }
    }));
    Section {
        sample: true,
        ..Section::new("Subtitles", Icon::Subtitles, rows)
    }
}

/// How big everything is drawn, which both programs have (docs/decisions/0058).
pub fn size_row() -> Row {
    Row::steps(
        "set-size",
        "Size of everything",
        "How big everything is drawn: bigger for a television across the room. Nothing gets \
         bigger than the window has room for.",
        |cx| size::picked(cx).screen(),
        size::pick_screen,
    )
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

/// One up or down among `count` rows where the names are along the bottom: they are past
/// the last row as well as before the first, and up from them is the last row.
fn around(selected: Option<usize>, count: usize, down: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match (selected, down) {
        (Some(at), true) if at >= last => None,
        (None, false) => Some(last),
        (at, true) => below(at, count),
        (at, false) => above(at),
    }
}

/// The place one on from `at` among `count`, or one back, and no further than either end
/// unless they go `round`; with no way said, the next, and the first after the last: for
/// one press that goes through them all.
fn moved(at: usize, count: usize, way: Option<bool>, round: bool) -> usize {
    let last = count.saturating_sub(1);
    match way {
        Some(true) if round && at >= last => 0,
        Some(true) => (at + 1).min(last),
        Some(false) if round && at == 0 => last,
        Some(false) => at.saturating_sub(1),
        None => (at + 1) % count.max(1),
    }
}

/// The same among several that may be listed the most first: `at` and what comes back are
/// places in the list, and on is towards more.
fn turned(at: usize, count: usize, way: Option<bool>, round: bool, most_first: bool) -> usize {
    let last = count.saturating_sub(1);
    let flip = |place: usize| {
        if most_first {
            last - place.min(last)
        } else {
            place
        }
    };
    flip(moved(flip(at), count, way, round))
}

/// How a row is set, as its end shows it.
#[derive(Debug, PartialEq)]
enum Set {
    Switch(bool),
    Steps(usize),
    /// One of several: all their names, which it is, and whether there is one to go back
    /// to and one to go on to.
    Several(Vec<String>, usize, bool, bool),
    Does(&'static str, bool),
}

/// The screen was left.
pub struct Left;

impl EventEmitter<Left> for Settings {}

pub struct Settings {
    focus: FocusHandle,
    sections: Vec<Section>,
    /// Which of them shows.
    section: usize,
    /// The row of it the selection is on. On none, it is on the sections' names.
    selected: Option<usize>,
    /// The list of all that a row of several can be, while it is open: the row, and which
    /// of them the selection is on.
    list: Option<(usize, usize)>,
    scroll: ScrollHandle,
    /// As of the last render: the window is a narrow one, with the names along its bottom.
    narrow: bool,
    /// The picture the line of subtitles stands on: what subtitles are for is to be read
    /// on a picture. The one the programs carry, until a program has a better.
    plate: Arc<Image>,
}

impl Settings {
    /// The screen with `sections`. One with no rows is not named.
    pub fn new(sections: Vec<Section>, cx: &mut Context<Self>) -> Self {
        let sections = sections.into_iter().filter(|one| !one.rows.is_empty());
        Self {
            focus: cx.focus_handle(),
            sections: sections.collect(),
            section: 0,
            selected: Some(0),
            list: None,
            scroll: ScrollHandle::new(),
            narrow: false,
            plate: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                SAMPLE_PICTURE.to_vec(),
            )),
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The line of subtitles stands on `picture` from now on.
    pub fn stand_on(&mut self, picture: Arc<Image>, cx: &mut Context<Self>) {
        self.plate = picture;
        cx.notify();
    }

    /// The rows of the section that shows.
    fn rows(&self) -> &[Row] {
        self.sections.get(self.section).map_or(&[], |one| &one.rows)
    }

    /// The row the selection is on, unless it is on the sections' names.
    fn row(&self) -> Option<&Row> {
        self.selected.and_then(|at| self.rows().get(at))
    }

    /// What a scripted run says of the screen: which section shows, which row the
    /// selection is on, how that is set, and what the selection is on in its list while
    /// that is open.
    pub fn said(&self, cx: &App) -> String {
        let section = self.sections.get(self.section).map_or("", |one| one.name);
        let Some(row) = self.row() else {
            return format!("section={section:?} keys=sections");
        };
        let mut choosing = String::new();
        let set = match Self::set(row, cx) {
            Set::Switch(on) => if on { "on" } else { "off" }.to_owned(),
            Set::Steps(at) => at.to_string(),
            Set::Several(mut names, at, ..) => {
                if let Some(on) = self.list.and_then(|(_, on)| names.get(on)) {
                    choosing = format!(" choosing={on:?}");
                }
                names.swap_remove(at)
            }
            Set::Does(word, _) => word.to_owned(),
        };
        format!(
            "section={section:?} setting={:?} set={set:?}{choosing}",
            row.label
        )
    }

    fn set(row: &Row, cx: &App) -> Set {
        match &row.how {
            How::Switch(is, _) => Set::Switch(is(cx)),
            How::Steps(at, _) => Set::Steps(at(cx)),
            How::Several {
                all,
                round,
                most_first,
                ..
            } => {
                let (names, at) = all(cx);
                let at = at.min(names.len().saturating_sub(1));
                let to = |way| turned(at, names.len(), Some(way), *round, *most_first);
                let (back, forth) = (to(false) != at, to(true) != at);
                Set::Several(names, at, back, forth)
            }
            How::Does(said, _) => {
                let (word, done) = said(cx);
                Set::Does(word, done)
            }
        }
    }

    /// Sets the row at `index` one on (`Some(true)`) or one back, or, picked with no way
    /// said, to its next.
    fn change(&mut self, index: usize, way: Option<bool>, cx: &mut Context<Self>) {
        let Some(how) = self.rows().get(index).map(|row| row.how.clone()) else {
            return;
        };
        match how {
            // On to the right and off to the left, and the other when picked.
            How::Switch(is, set) => {
                let on = way.unwrap_or(!is(cx));
                set(on, cx);
            }
            How::Steps(at, set) => {
                let step = moved(at(cx), size::STEPS, way, false);
                set(step, cx);
            }
            How::Several {
                all,
                set,
                round,
                most_first,
            } => {
                let (names, at) = all(cx);
                set(turned(at, names.len(), way, round, most_first), cx);
            }
            // Not by going back from it.
            How::Does(_, does) if way != Some(false) => does(cx),
            How::Does(..) => {}
        }
        // Into view again: what was set may be how big everything is.
        self.select(self.selected, cx);
    }

    /// The row at `index` was picked by a pointer or by the keys: one of several lists
    /// them all, to pick from with all of them in view, and any other goes to its next.
    fn press(&mut self, index: usize, cx: &mut Context<Self>) {
        let several = self.rows().get(index).and_then(|row| match &row.how {
            How::Several { all, .. } => Some(all.clone()),
            _ => None,
        });
        match several {
            Some(all) => {
                self.list = Some((index, all(cx).1));
                cx.notify();
            }
            None => self.change(index, None, cx),
        }
    }

    /// Sets the row whose list is open to what the selection is on there, and puts the
    /// list away.
    fn choose(&mut self, cx: &mut Context<Self>) {
        let Some((index, on)) = self.list.take() else {
            return;
        };
        if let Some(How::Several { set, .. }) = self.rows().get(index).map(|row| row.how.clone()) {
            set(on, cx);
        }
        self.select(self.selected, cx);
    }

    /// How many steps in from its rows the user is: one, while a list is open. What a
    /// browser's own way back counts (docs/decisions/0089).
    pub fn depth(&self) -> usize {
        usize::from(self.list.is_some())
    }

    /// Puts the open list away with nothing picked. False if none was open.
    fn close(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.list.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// The selection in the open list goes one down or one up, and no further than its
    /// ends. False if none is open.
    fn step_in_list(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let Some((index, on)) = self.list else {
            return false;
        };
        let count = match self.rows().get(index).map(|row| &row.how) {
            Some(How::Several { all, .. }) => all(cx).0.len(),
            _ => 0,
        };
        self.list = Some((index, moved(on, count, Some(down), false)));
        cx.notify();
        true
    }

    /// The selection goes to the row at `index` of the section that shows, which is
    /// brought into view, or with none onto the sections' names.
    fn select(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let last = self.rows().len().saturating_sub(1);
        self.selected = index.map(|at| at.min(last));
        match self.selected {
            // The last row comes with what stands under it.
            Some(at) => self.scroll.scroll_to_item(at + usize::from(at == last)),
            // Names along the bottom are in view whatever the rows show.
            None if self.narrow => {}
            None => self.scroll.scroll_to_item(0),
        }
        cx.notify();
    }

    /// Up or down was pressed, outside a list.
    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.rows().len();
        let to = match (self.narrow, down) {
            (true, _) => around(self.selected, count, down),
            (false, true) => below(self.selected, count),
            (false, false) => above(self.selected),
        };
        self.select(to, cx);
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
        self.list = None;
        self.section = index.min(self.sections.len().saturating_sub(1));
        self.scroll.scroll_to_item(0);
        self.select(self.selected.map(|_| 0), cx);
    }

    /// Shows the section after the one that shows, or the one before it, and round.
    fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        let count = self.sections.len().max(1);
        let by = if on { 1 } else { count - 1 };
        self.show((self.section + by) % count, cx);
    }

    /// Left or right was pressed: on a row that sets it, on the names it goes to the
    /// section beside, and no further than the first and the last. Not while a list is
    /// open, which goes up and down.
    fn sideways(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.list.is_some() {
            return;
        }
        match self.selected {
            Some(index) => self.change(index, Some(on), cx),
            None if on => self.show(self.section + 1, cx),
            None => self.show(self.section.saturating_sub(1), cx),
        }
    }

    /// The row's end: how it is set, and what to click to set it.
    fn end(&self, index: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let on = Some(index) == self.selected;
        let lit = if on { theme::TEXT } else { theme::TEXT_QUIET };
        // How every row is set ends at one line; the way to turn one on stands after it.
        let after = TURN + TURN_GAP;
        // A place as big as a way to turn a row, for a sign.
        let place = || {
            div()
                .flex_none()
                .size(sized(TURN))
                .flex()
                .items_center()
                .justify_center()
        };
        match Self::set(row, cx) {
            Set::Switch(is) => parts::switch(is).mr(sized(after)).into_any_element(),
            Set::Steps(at) => {
                let pick = cx.listener(move |this, step: &usize, _, cx| {
                    this.point(index, cx);
                    let how = this.rows().get(index).map(|row| row.how.clone());
                    if let Some(How::Steps(_, set)) = how {
                        set(*step, cx);
                    }
                });
                size::steps(row.name, at, pick)
                    .mr(sized(after))
                    .into_any_element()
            }
            // A controller goes through them where they stand: the ways to turn show on
            // the row the selection is on, each only where there is somewhere to go, and
            // as far apart as the longest name needs, so that they stay where they are.
            Set::Several(mut names, at, back, forth) if cx.has_global::<pad::InUse>() => {
                let longest = names.iter().map(|name| name.chars().count()).max();
                let room = longest.unwrap_or(0) as f32 * LETTER;
                let arrow = |id: &'static str, icon: Icon, forward: bool, there: bool| {
                    place()
                        .id((id, index))
                        .rounded_full()
                        .when(on && there, |arrow| {
                            arrow
                                .cursor_pointer()
                                .hover(|style| style.bg(rgba(theme::ON_PICTURE_HOVER)))
                                .active(|style| style.bg(rgba(theme::ON_PICTURE_PRESSED)))
                                .child(icon.sized(14., theme::TEXT))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.change(index, Some(forward), cx);
                                }))
                        })
                };
                div()
                    .flex()
                    .items_center()
                    .gap(sized(TURN_GAP))
                    .child(arrow("less", Icon::Back, false, back))
                    .child(
                        div()
                            .min_w(sized(room))
                            .flex()
                            .justify_center()
                            .text_color(rgb(lit))
                            .child(names.swap_remove(at)),
                    )
                    .child(arrow("more", Icon::Forth, true, forth))
                    .into_any_element()
            }
            // A pointer and the keys pick from all of them: the sign says there is a list.
            Set::Several(mut names, at, ..) => div()
                .flex()
                .items_center()
                .gap(sized(TURN_GAP))
                .text_color(rgb(lit))
                .child(names.swap_remove(at))
                .child(place().child(Icon::Down.sized(14., lit)))
                .into_any_element(),
            Set::Does(word, done) => div()
                .flex()
                .items_center()
                .gap(sized(TURN_GAP))
                .text_color(rgb(lit))
                .child(word)
                .child(place().child(if done {
                    Icon::Check.sized(16., theme::VOLT)
                } else {
                    Icon::Forth.sized(14., lit)
                }))
                .into_any_element(),
        }
    }

    /// All that the row at `index` can be, under its end: a tick at what it is, and the
    /// selection `on` one of them. Drawn over everything, whatever the rows scroll in.
    fn listed(&self, index: usize, on: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Set::Several(names, at, ..) = Self::set(self.rows().get(index)?, cx) else {
            return None;
        };
        let options = names.into_iter().enumerate().map(|(option, name)| {
            parts::row(("option", option), option == on)
                .debug_selector(move || format!("option-{option}"))
                .child(name)
                .child(
                    parts::row_end()
                        .w(sized(16.))
                        .children((option == at).then(|| Icon::Check.sized(16., theme::VOLT))),
                )
                // The selection is where the pointer is, here too.
                .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                    let over = *over && parts::selecting(window);
                    if over && this.list.is_some_and(|(_, on)| on != option) {
                        this.list = this.list.map(|(row, _)| (row, option));
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.list = this.list.map(|(row, _)| (row, option));
                    this.choose(cx);
                }))
        });
        let panel = parts::panel()
            .debug_selector(|| "options".to_owned())
            .occlude()
            .min_w(sized(200.))
            .flex()
            .flex_col()
            .text_size(sized(15.))
            .font_weight(FontWeight::MEDIUM)
            .children(options);
        // Its upper right corner under the row's end, however high the row is, and inside
        // the window wherever that is.
        let hung = anchored()
            .anchor(Anchor::TopRight)
            .snap_to_window_with_margin(px(8.))
            .child(panel);
        Some(
            div()
                .absolute()
                .top(relative(1.))
                .right(sized(8.))
                .child(deferred(hung).with_priority(1))
                .into_any_element(),
        )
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
        // GPUI draws no line around letters: the same words in the edge's colour behind
        // them, a little off each way, or off one way for a shadow.
        let [red, green, blue] = look.edge_colour.rgb();
        let edge = rgb(u32::from_be_bytes([0, red, green, blue]));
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
                    .text_color(edge)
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
            .child(
                img(self.plate.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(sized(12.))
                    .object_fit(ObjectFit::Cover),
            )
            .child(words)
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Under a finger no row is lit, and each says what it does: there is no one to
        // say it for, and to touch a row for its words would be to set it.
        let selecting = parts::selecting(window);
        let width = f32::from(window.viewport_size().width) / size::times(window);
        let wide = width >= WIDE;
        self.narrow = width < size::NARROW;
        let narrow = self.narrow;
        // Less around everything in a narrow window, where the way back has no edge to
        // stand in.
        let edge = size::edge(width);
        let selected = self.row().map(Row::words);
        let head = div()
            .flex_none()
            .pt(sized(28.))
            .pb(sized(10.))
            // The way back stands in the edge, so that the name begins where the rows do.
            .pl(sized((edge - 44.).max(4.)))
            .pr(sized(edge))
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
        let names = self.sections.iter().enumerate().map(|(at, section)| {
            let on = at == self.section;
            let place = if narrow {
                let colour = if on { theme::TEXT } else { theme::TEXT_QUIET };
                parts::tab(
                    ("section", at),
                    section.sign.sized(22., colour),
                    section.name,
                    on,
                )
            } else {
                parts::place(("section", at), section.name, on)
            };
            let place = place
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
        let names = if narrow {
            // A bar along the bottom, as Blitfin's is there, the names sharing its width.
            div()
                .debug_selector(|| "sections".to_owned())
                .flex_none()
                .w_full()
                .h(sized(TABS))
                .flex()
                .items_center()
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .children(names)
        } else {
            div()
                .flex_none()
                .pl(sized(edge - INSET))
                .pr(sized(edge))
                .pb(sized(16.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(sized(4.))
                .children(names)
                .child(div().pl(sized(8.)).flex().gap(sized(6.)).children(bumpers))
        };
        let (top, bottom) = if narrow {
            (None, Some(names))
        } else {
            (Some(names), None)
        };
        let mut list = Vec::new();
        for (at, row) in self.rows().to_vec().into_iter().enumerate() {
            let on = Some(at) == self.selected;
            // Without room beside the rows, what the row does is said under its name.
            let says = ((on || !selecting) && !wide).then(|| {
                div()
                    .text_size(sized(13.))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(relative(1.4))
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(row.says)
            });
            let end = self.end(at, &row, cx);
            let open = self.list.filter(|(index, _)| *index == at);
            let listed = open.and_then(|(_, option)| self.listed(at, option, cx));
            let name = row.name;
            list.push(
                parts::row(("setting", at), on)
                    .debug_selector(move || name.to_owned())
                    .relative()
                    .min_h(sized(48.))
                    .text_size(sized(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(row.label)
                            .children(says),
                    )
                    .child(parts::row_end().child(end))
                    .children(listed)
                    // The selection is where the pointer is: one row is lit, not two.
                    .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                        if *over && parts::selecting(window) {
                            this.point(at, cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.point(at, cx);
                        this.press(at, cx);
                    }))
                    .into_any_element(),
            );
        }
        let section = self.sections.get(self.section);
        if let Some(line) = section.and_then(|section| section.under.clone()) {
            list.push(
                div()
                    .px(sized(12.))
                    .pt(sized(24.))
                    .text_size(sized(13.))
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(line)
                    .into_any_element(),
            );
        }
        let list = div()
            .id("settings")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pl(sized(edge - INSET))
            .pr(sized(if wide { INSET } else { edge - INSET }))
            .pb(sized(24.))
            .flex()
            .flex_col()
            .children(list);
        let sample = section.is_some_and(|section| section.sample);
        // Without room beside the rows the line of subtitles stands over them, where it
        // stays while they go up and down.
        let height = f32::from(window.viewport_size().height) / size::times(window);
        let over = (sample && !wide && height >= TALL).then(|| {
            div()
                .flex_none()
                .max_w(sized(SIDE + 2. * edge))
                .px(sized(edge))
                .child(self.sample(cx))
        });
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
                .children(sample.then(|| self.sample(cx)))
                .children(selected.map(|(_, label, _)| {
                    div()
                        .text_size(sized(17.))
                        .font_weight(FontWeight::BOLD)
                        .child(label)
                }))
                .children(selected.map(|(.., says)| {
                    div()
                        .text_size(sized(15.))
                        .line_height(relative(1.5))
                        .text_color(rgb(theme::TEXT_QUIET))
                        .child(says)
                }))
        });
        // While a list is open, a press anywhere else puts it away and does nothing more.
        let behind = self.list.is_some().then(|| {
            let away = div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.close(cx);
                    }),
                );
            deferred(away).with_priority(0)
        });
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::TEXT))
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Up, _, cx| {
                if !this.step_in_list(false, cx) {
                    this.step(false, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Down, _, cx| {
                if !this.step_in_list(true, cx) {
                    this.step(true, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Less, _, cx| this.sideways(false, cx)))
            .on_action(cx.listener(|this, _: &More, _, cx| this.sideways(true, cx)))
            .on_action(cx.listener(|this, _: &Before, _, cx| this.turn(false, cx)))
            .on_action(cx.listener(|this, _: &After, _, cx| this.turn(true, cx)))
            .on_action(cx.listener(|this, _: &Pick, _, cx| {
                match (this.list, this.selected) {
                    (Some(_), _) => this.choose(cx),
                    // Picked on the names, the selection goes into the section.
                    (None, None) => this.select(Some(0), cx),
                    // A controller's button goes on to the next, where the row stands.
                    (None, Some(index)) if cx.has_global::<pad::InUse>() => {
                        this.change(index, None, cx);
                    }
                    (None, Some(index)) => this.press(index, cx),
                }
            }))
            // Back from a list is to its row, and from there out of the screen.
            .on_action(cx.listener(|this, _: &Leave, _, cx| {
                if !this.close(cx) {
                    cx.emit(Left);
                }
            }))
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
            .children(top)
            .children(over)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(sized(36.))
                    .child(
                        // No wider than the window, whatever its rows say: what a
                        // row does is said in as many lines as it takes.
                        crate::scrollbar::beside(list, "settings-bar", &self.scroll)
                            .min_w_0()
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
            .children(bottom)
            .children(behind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtitles::{SubtitleColour, SubtitlePosition};
    use gpui::{Entity, TestAppContext, VisualTestContext};

    #[test]
    fn a_row_is_set_one_on_or_back_and_goes_round_only_when_picked() {
        assert_eq!(moved(0, 4, Some(true), false), 1);
        assert_eq!(
            moved(3, 4, Some(true), false),
            3,
            "no further than the last"
        );
        assert_eq!(moved(0, 4, Some(false), false), 0, "nor than the first");
        assert_eq!(
            moved(3, 4, None, false),
            0,
            "picked, the first follows the last"
        );
        assert_eq!(moved(0, 0, None, false), 0);
        // What is not from less to more goes round either way.
        assert_eq!(moved(3, 4, Some(true), true), 0);
        assert_eq!(moved(0, 4, Some(false), true), 3);
        // Listed the most first, on is up the list, and no further than its top.
        assert_eq!(turned(2, 5, Some(true), false, true), 1);
        assert_eq!(turned(0, 5, Some(true), false, true), 0);
        assert_eq!(turned(4, 5, Some(false), false, true), 4);
        assert_eq!(
            turned(0, 5, None, false, true),
            4,
            "picked, round from the top"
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

    #[test]
    fn names_along_the_bottom_are_past_the_last_row_too() {
        assert_eq!(around(Some(3), 4, true), None, "onto the names");
        assert_eq!(
            around(None, 4, false),
            Some(3),
            "and up from them, the last row"
        );
        assert_eq!(around(None, 4, true), Some(0));
        assert_eq!(
            around(Some(0), 4, false),
            None,
            "as where they are along the top"
        );
        assert_eq!(around(Some(1), 4, true), Some(2));
        assert_eq!(around(None, 0, true), None);
    }

    #[test]
    fn what_both_programs_have_says_what_it_does() {
        let subtitles = subtitle_section();
        assert!(subtitles.sample);
        let mut rows = subtitles.rows;
        // How big they are, and a row to each part of how they look.
        assert_eq!(rows.len(), 1 + Part::ALL.len());
        rows.push(size_row());
        let mut names = Vec::new();
        for row in &rows {
            let (name, label, says) = row.words();
            assert!(!label.is_empty() && says.ends_with('.'), "{name}");
            names.push(name);
        }
        // No two go by one name: a run finds each by its own.
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), rows.len());
    }

    fn shown(cx: &mut TestAppContext) -> (Entity<Settings>, &mut VisualTestContext) {
        cx.update(bind_keys);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let general = Section::new("General", Icon::Options, vec![size_row()])
                .under("Of a test".to_owned());
            let view = Settings::new(vec![subtitle_section(), general], cx);
            window.focus(&view.focus_handle(), cx);
            view
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn look(cx: &mut VisualTestContext) -> subtitles::SubtitleLook {
        cx.update(|_, cx| subtitles::picked(cx))
    }

    #[gpui::test]
    fn the_keys_pick_from_a_list_of_all_there_is(cx: &mut TestAppContext) {
        let (view, cx) = shown(cx);
        let said = |cx: &mut VisualTestContext| view.read_with(cx, |this, cx| this.said(cx));
        assert_eq!(said(cx), "section=\"Subtitles\" setting=\"Size\" set=\"0\"");

        // Enter on a row of several lists them, the selection on what it is.
        cx.simulate_keystrokes("down enter");
        assert!(cx.debug_bounds("options").is_some());
        assert_eq!(
            said(cx),
            "section=\"Subtitles\" setting=\"Colour\" set=\"White\" choosing=\"White\""
        );
        // Up and down are in the list, and no further than its ends; left and right do
        // nothing there.
        cx.simulate_keystrokes("up down down right left");
        assert!(said(cx).ends_with("set=\"White\" choosing=\"Cyan\""));
        assert_eq!(look(cx).colour, SubtitleColour::White);
        // Enter picks, and the list goes.
        cx.simulate_keystrokes("enter");
        assert_eq!(look(cx).colour, SubtitleColour::Cyan);
        assert!(cx.debug_bounds("options").is_none());
        assert!(said(cx).ends_with("setting=\"Colour\" set=\"Cyan\""));

        // Back from a list is to its row, with nothing picked; from the row, out.
        cx.simulate_keystrokes("enter down escape");
        assert_eq!(look(cx).colour, SubtitleColour::Cyan);
        assert!(cx.debug_bounds("options").is_none());
        assert!(cx.debug_bounds("set-colour").is_some());

        // Left and right still set a row one back and one on without the list: round for
        // what is not from less to more, and no further than its ends for what is.
        cx.simulate_keystrokes("left left left");
        assert_eq!(look(cx).colour, SubtitleColour::Green);
        for _ in 0..6 {
            cx.simulate_keystrokes("down");
        }
        assert!(said(cx).contains("setting=\"Position\" set=\"Bottom\""));
        cx.simulate_keystrokes("left right right right");
        assert_eq!(look(cx).position, SubtitlePosition::High);
    }

    #[gpui::test]
    fn a_pointer_picks_from_the_list_and_a_press_elsewhere_puts_it_away(cx: &mut TestAppContext) {
        let (view, cx) = shown(cx);
        let middle = |name: &'static str, cx: &mut VisualTestContext| {
            cx.debug_bounds(name).map(|bounds| bounds.center())
        };
        let click = |at, cx: &mut VisualTestContext| {
            cx.simulate_click(at, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        // A click on the row lists what it can be.
        let row = middle("set-colour", cx).unwrap();
        click(row, cx);
        assert!(cx.debug_bounds("options").is_some());
        // One on what is listed picks it.
        let yellow = middle("option-1", cx).unwrap();
        click(yellow, cx);
        assert_eq!(look(cx).colour, SubtitleColour::Yellow);
        assert!(cx.debug_bounds("options").is_none());
        // A press elsewhere puts the list away, and does nothing to what is under it.
        click(row, cx);
        assert!(cx.debug_bounds("options").is_some());
        let elsewhere = middle("set-subtitle-size", cx).unwrap();
        click(elsewhere, cx);
        assert!(cx.debug_bounds("options").is_none());
        assert_eq!(look(cx).colour, SubtitleColour::Yellow);
        assert_eq!(cx.update(|_, cx| size::picked(cx).subtitles()), 0);
        let _ = view;
    }

    #[gpui::test]
    fn a_controller_goes_through_them_where_they_stand(cx: &mut TestAppContext) {
        let (view, cx) = shown(cx);
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
            cx.run_until_parked();
        };
        use pad::Button as B;
        press(B::Down, cx);
        // Accept is the next, and round, with no list.
        press(B::Accept, cx);
        assert_eq!(look(cx).colour, SubtitleColour::Yellow);
        assert!(cx.debug_bounds("options").is_none());
        press(B::Right, cx);
        press(B::Left, cx);
        press(B::Left, cx);
        assert_eq!(look(cx).colour, SubtitleColour::White);
        // The two upper buttons go from section to section.
        press(B::RightBumper, cx);
        let said = view.read_with(cx, |this, cx| this.said(cx));
        assert_eq!(
            said,
            "section=\"General\" setting=\"Size of everything\" set=\"0\""
        );
        // A list a pointer opened is the controller's to pick from too.
        press(B::LeftBumper, cx);
        press(B::Down, cx);
        view.update(cx, |this, cx| this.press(1, cx));
        press(B::Down, cx);
        press(B::Accept, cx);
        assert_eq!(look(cx).colour, SubtitleColour::Yellow);
    }
}
