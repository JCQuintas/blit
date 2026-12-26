//! Everything there is to set, in one place (docs/decisions/0073): a row to each, how it
//! is set at its end, and beside the rows what the one the selection is on does. Up and
//! down go from row to row, left and right change the one the selection is on, and picking
//! it goes on to its next: nothing here leads to a second screen.

use crate::server::{self, Connection};
use app::{
    Icon, legend, pad,
    parts::{self, Edge},
    size::{self, sized},
    subtitles::{self, SubtitleBack, SubtitleEdge},
    theme,
};
use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, FontWeight, KeyBinding, MouseButton,
    NavigationDirection, ScrollHandle, Task, Window, actions, black, div, prelude::*, relative,
    rgb, rgba,
};

actions!(settings, [Up, Down, Less, More, Pick, Leave]);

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
        KeyBinding::new(legend::KEY, legend::ShowKeys, context),
        // A controller's buttons (`app::pad`); its ways to move are the arrows.
        KeyBinding::new("padaccept", Pick, context),
        KeyBinding::new("padback", Leave, context),
    ]);
}

/// What a controller's buttons do here, and the keys, for the line that says so.
const PAD_LEGEND: [(pad::Button, &str); 3] = [
    (pad::Button::Left, "→ change"),
    (pad::Button::Accept, "next"),
    (pad::Button::Back, "back"),
];
const KEYS_LEGEND: [(&str, &str); 4] = [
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
    Edge,
    Behind,
    Size,
    Clear,
}

/// All of them, a group to a name.
const GROUPS: [(&str, &[Row]); 5] = [
    (
        "Playback",
        &[Row::Quality, Row::Skips, Row::GoesOn, Row::Step],
    ),
    ("Sound", &[Row::Passthrough]),
    (
        "Subtitles",
        &[Row::SubtitleSize, Row::Colour, Row::Edge, Row::Behind],
    ),
    ("Display", &[Row::Size]),
    ("This device", &[Row::Clear]),
];

/// Those there are here: nobody is offered sound passed through where no player does it.
fn rows(passes: bool) -> Vec<Row> {
    let all = GROUPS.iter().flat_map(|(_, rows)| rows.iter().copied());
    all.filter(|row| passes || *row != Row::Passthrough)
        .collect()
}

impl Row {
    fn label(self) -> &'static str {
        match self {
            Self::Quality => "Maximum quality",
            Self::Skips => "Skip intros and credits",
            Self::GoesOn => "Play the next episode",
            Self::Step => "Jump back and forward",
            Self::Passthrough => "Pass surround sound through",
            Self::SubtitleSize => "Size",
            Self::Colour => "Colour",
            Self::Edge => "Edge",
            Self::Behind => "Background",
            Self::Size => "Size of everything",
            Self::Clear => "Clear what is kept",
        }
    }

    /// What it does, for beside the rows while the selection is on it.
    fn says(self) -> &'static str {
        match self {
            Self::Quality => {
                "The most a video may take of the connection. The server converts what takes \
                 more, which costs it work and some of the picture. Original quality plays \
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
            Self::Edge => "What is around the letters, to tell them from the picture.",
            Self::Behind => "What is behind the words, where the picture is too bright for them.",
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
            Self::SubtitleSize | Self::Colour | Self::Edge | Self::Behind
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
            Self::Edge => "set-edge",
            Self::Behind => "set-behind",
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

/// Where the row at `selected` of `rows` stands among the list's children, which have the
/// name of each group before its rows.
fn child_of(rows: &[Row], selected: usize) -> usize {
    let row = rows[selected];
    let shown = |(_, of): &&(&str, &[Row])| of.iter().any(|one| rows.contains(one));
    let before = GROUPS.iter().filter(shown);
    selected + before.take_while(|(_, of)| !of.contains(&row)).count() + 1
}

/// The screen was left.
pub(crate) struct Left;

impl EventEmitter<Left> for Settings {}

pub(crate) struct Settings {
    connection: Connection,
    focus: FocusHandle,
    rows: Vec<Row>,
    selected: usize,
    scroll: ScrollHandle,
    /// What is kept was taken away since this was opened.
    cleared: bool,
    clearing: Task<()>,
}

impl Settings {
    pub(crate) fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        Self {
            connection,
            focus: cx.focus_handle(),
            rows: rows(app::passes_sound()),
            selected: 0,
            scroll: ScrollHandle::new(),
            cleared: false,
            clearing: Task::ready(()),
        }
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// What a scripted run says of the screen: which row the selection is on, and how
    /// that is set.
    pub(crate) fn said(&self, cx: &App) -> String {
        let row = self.rows[self.selected];
        let set = match self.set(row, cx) {
            Set::Switch(on) => if on { "on" } else { "off" }.to_owned(),
            Set::Steps(at) => at.to_string(),
            Set::Turn(name, ..) => name,
            Set::Does(word) => word.to_owned(),
        };
        format!("setting={:?} set={set:?}", row.label())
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
            Row::Edge => round(subtitles::name(&subtitles::EDGES, look.edge)),
            Row::Behind => round(subtitles::name(&subtitles::BACKS, look.back)),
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
            Row::Colour | Row::Edge | Row::Behind => {
                let (mut look, on) = (subtitles::picked(cx), way.unwrap_or(true));
                match row {
                    Row::Colour => {
                        look.colour = subtitles::beside(&subtitles::COLOURS, look.colour, on);
                    }
                    Row::Edge => look.edge = subtitles::beside(&subtitles::EDGES, look.edge, on),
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

    /// The selection goes to the row at `index`, which is brought into view.
    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let last = self.rows.len().saturating_sub(1);
        self.selected = index.min(last);
        // The first row comes with the name over it, the last with the line under it.
        let child = child_of(&self.rows, self.selected);
        self.scroll.scroll_to_item(match self.selected {
            0 => 0,
            selected if selected == last => child + 1,
            _ => child,
        });
        cx.notify();
    }

    /// The row's end: how it is set, and what to click to set it.
    fn end(&self, index: usize, row: Row, cx: &mut Context<Self>) -> AnyElement {
        let on = index == self.selected;
        let lit = if on { theme::TEXT } else { theme::TEXT_QUIET };
        // How every row is set ends at one line; the way to turn one on stands after it.
        let after = TURN + TURN_GAP;
        match self.set(row, cx) {
            Set::Switch(is) => parts::switch(is).mr(sized(after)).into_any_element(),
            Set::Steps(at) => {
                let pick = cx.listener(move |this, step: &usize, _, cx| {
                    this.select(index, cx);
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

    /// A line of subtitles as they will be drawn, over something like a picture: each step
    /// as much bigger than the last as it is on what plays.
    fn sample(cx: &App) -> gpui::Div {
        let (look, sizes) = (subtitles::picked(cx), size::picked(cx));
        let [red, green, blue] = look.colour.rgb();
        let colour = rgb(u32::from_be_bytes([0, red, green, blue]));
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
            .font_weight(FontWeight::SEMIBOLD)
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
        div()
            .debug_selector(|| "subtitle-sample".to_owned())
            .w_full()
            .h(sized(high))
            .mb(sized(12.))
            .pb(sized(high / 10.))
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
            .child(words)
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = f32::from(window.viewport_size().width) / size::times(window) >= WIDE;
        let selected = self.rows[self.selected];
        let head = div()
            .flex_none()
            .pt(sized(28.))
            .pb(sized(14.))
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
        // The groups' names and the rows, one after another: `select` counts on it.
        let mut index = 0;
        let mut list = Vec::new();
        for (group, of) in GROUPS {
            let of: Vec<Row> = of
                .iter()
                .filter(|row| self.rows.contains(row))
                .copied()
                .collect();
            if of.is_empty() {
                continue;
            }
            let first = list.is_empty();
            let name = parts::group(group).when(first, |name| name.pt(sized(0.)));
            list.push(name.into_any_element());
            for row in of {
                let (at, on) = (index, index == self.selected);
                index += 1;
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
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select(at, cx);
                            this.change(row, None, cx);
                        }))
                        .into_any_element(),
                );
            }
        }
        // Whose settings these are, and of what.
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
        let side = wide.then(|| {
            div()
                .flex_none()
                .w(sized(SIDE + EDGE))
                .pr(sized(EDGE))
                .flex()
                .flex_col()
                .gap(sized(6.))
                .debug_selector(|| "says".to_owned())
                .children(selected.of_subtitles().then(|| Self::sample(cx)))
                .child(
                    div()
                        .text_size(sized(17.))
                        .font_weight(FontWeight::BOLD)
                        .child(selected.label()),
                )
                .child(
                    div()
                        .text_size(sized(15.))
                        .line_height(relative(1.5))
                        .text_color(rgb(theme::TEXT_QUIET))
                        .child(selected.says()),
                )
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
                this.select(this.selected.saturating_sub(1), cx);
            }))
            .on_action(cx.listener(|this, _: &Down, _, cx| this.select(this.selected + 1, cx)))
            .on_action(cx.listener(|this, _: &Less, _, cx| {
                this.change(this.rows[this.selected], Some(false), cx);
            }))
            .on_action(cx.listener(|this, _: &More, _, cx| {
                this.change(this.rows[this.selected], Some(true), cx);
            }))
            .on_action(cx.listener(|this, _: &Pick, _, cx| {
                this.change(this.rows[this.selected], None, cx);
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
    fn every_row_is_in_a_group_and_says_what_it_does() {
        let all = rows(true);
        assert_eq!(all.len(), 11);
        for row in &all {
            assert!(
                !row.label().is_empty() && row.says().ends_with('.'),
                "{row:?}"
            );
        }
        // No two go by one name: a run finds each by its own.
        let mut names: Vec<&str> = all.iter().map(|row| row.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
        // The list has each group's name before its rows, and no name for a group that
        // has none here.
        assert_eq!(child_of(&all, 0), 1);
        let size = |rows: &[Row]| rows.iter().position(|row| *row == Row::Size).unwrap();
        assert_eq!(child_of(&all, size(&all)), size(&all) + 4);
        let fewer = rows(false);
        assert_eq!(child_of(&fewer, size(&fewer)), size(&fewer) + 3);
        // Where no player passes sound through, nobody is offered it.
        assert!(!rows(false).contains(&Row::Passthrough));
        assert_eq!(rows(false).len(), all.len() - 1);
    }
}
