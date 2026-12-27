//! The parts the screens of both programs are made of, each drawn once, so that a button is
//! the same button everywhere (docs/decisions/0068). `design/` shows them on the sheet of
//! what the brand is, and the lengths here are that page's: sixteen of these points are
//! one of its rems.

use crate::{Icon, size::sized, theme};
use gpui::{
    Animation, AnimationExt as _, App, Background, BoxShadow, Div, ElementId, FontWeight, Rgba,
    SharedString, Stateful, Window, div, hsla, linear_color_stop, linear_gradient, point,
    prelude::*, px, relative, rgb, rgba,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The programs' marks, both of blocks: a blit moves a block of picture to the screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A triangle that points on, as what plays does.
    Blit,
    /// A fin.
    Blitfin,
}

impl Mark {
    /// Each column of the mark: how many blocks down it begins, and how many it has
    /// (`tools/package/icons`).
    fn columns(self) -> [(f32, usize); 5] {
        match self {
            Self::Blit => [(0., 5), (0.5, 4), (1., 3), (1.5, 2), (2., 1)],
            Self::Blitfin => [(4., 1), (3., 2), (2., 3), (0., 5), (1., 4)],
        }
    }

    /// The columns side by side, `points` high. `column` makes each of its blocks.
    fn drawn<E: IntoElement>(self, points: f32, column: impl Fn(usize, Div) -> E) -> Div {
        // Five blocks and the four gaps between them, as the icons have them: 104 and 14.
        let block = points * 104. / 576.;
        let gap = points * 14. / 576.;
        let columns = self.columns().into_iter().zip(theme::MARK).enumerate().map(
            |(at, ((down, count), colour))| {
                let blocks = (0..count).map(|_| {
                    div()
                        .size(sized(block))
                        .rounded(sized(block * 0.17))
                        .bg(rgb(colour))
                });
                column(
                    at,
                    div()
                        .flex()
                        .flex_col()
                        .gap(sized(gap))
                        .pt(sized(down * (block + gap)))
                        .children(blocks),
                )
            },
        );
        div()
            .flex_none()
            .h(sized(points))
            .flex()
            .items_start()
            .gap(sized(gap))
            .children(columns)
    }
}

/// A program's mark, `points` high.
pub fn mark(which: Mark, points: f32) -> Div {
    which
        .drawn(points, |_, column| column)
        .debug_selector(|| "mark".to_owned())
}

/// The mark while something is waited for: its columns light one after another.
pub fn waiting(which: Mark, points: f32) -> Div {
    which
        .drawn(points, |at, column| {
            column.with_animation(
                ("waiting", at),
                Animation::new(Duration::from_millis(1100)).repeat(),
                move |column, turned| {
                    // Each column a little after the one before it: dim, up to full a
                    // third of the way through, and down again.
                    let through = (turned - at as f32 * 0.11).rem_euclid(1.);
                    let lit = if through < 0.35 {
                        through / 0.35
                    } else {
                        1. - (through - 0.35) / 0.65
                    };
                    column.opacity(0.22 + 0.78 * lit)
                },
            )
        })
        .debug_selector(|| "waiting".to_owned())
}

/// A program's name beside its mark, the letters `points` high.
pub fn wordmark(which: Mark, points: f32) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(sized(points * 0.45))
        .child(mark(which, points * 1.18))
        .child(
            div()
                .flex()
                .text_size(sized(points))
                .line_height(relative(1.))
                .font_family(theme::FONT_WIDE)
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(rgb(theme::TEXT))
                .child("blit")
                .children(
                    (which == Mark::Blitfin)
                        .then(|| div().text_color(rgb(theme::VOLT)).child("fin")),
                ),
        )
}

/// The face of somebody the server has no picture of: blocks again, the same ones for the
/// same name, one side of it the other's mirror as a face's is.
pub fn face(name: &str, points: f32) -> Div {
    face_of(name, points, 1.).rounded(sized(points * 0.22))
}

/// That face as a circle, as somebody's picture among others is: the blocks smaller, to
/// stand inside it.
pub fn round_face(name: &str, points: f32) -> Div {
    face_of(name, points, 0.72).rounded_full()
}

fn face_of(name: &str, points: f32, blocks: f32) -> Div {
    // FNV-1a, and from it a few numbers that look like chance.
    let mut seed = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let hue = (seed % 360) as f32 / 360.;
    let mut lit = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed % 100 >= 45
    };
    let (block, gap) = (points * blocks * 9. / 64., points * blocks / 64.);
    let rows = (0..5).map(|_| {
        let [outer, inner, middle] = [lit(), lit(), lit()];
        let blocks = [outer, inner, middle, inner, outer].map(|on| {
            div()
                .size(sized(block))
                .rounded(sized(block * 0.17))
                .when(on, |block| block.bg(hsla(hue, 0.9, 0.82, 1.)))
        });
        div().flex().gap(sized(gap)).children(blocks)
    });
    div()
        .flex_none()
        .size(sized(points))
        .bg(hsla(hue, 0.55, 0.3, 1.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(sized(gap))
        .children(rows.collect::<Vec<_>>())
}

/// A title as a poster sets it: in capitals and heavy, the letters `points` high.
pub fn title(text: impl AsRef<str>, points: f32) -> Div {
    div()
        .text_size(sized(points))
        .line_height(relative(0.95))
        .font_family(theme::FONT_NARROW)
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(rgb(theme::TEXT))
        .child(SharedString::from(text.as_ref().to_uppercase()))
}

/// What a button is filled with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// The one button of a screen that goes on: play, sign in, open.
    White,
    /// Beside it, on a picture.
    Glass,
    /// Beside it, on the ground or on a panel.
    Plain,
    /// What takes something away for good.
    Wrong,
}

impl Fill {
    /// What stands on it: for the sign on a button, which does not take the colour of the
    /// button's words.
    pub fn text(self) -> u32 {
        self.colours().3
    }

    /// The fill, the same under the pointer and held, and what stands on it.
    fn colours(self) -> (Rgba, Rgba, Rgba, u32) {
        match self {
            Self::White => (
                rgb(theme::WHITE),
                rgb(theme::WHITE_OVER),
                rgb(theme::WHITE_PRESSED),
                theme::INK,
            ),
            Self::Glass => (
                rgba(theme::ON_PICTURE),
                rgba(theme::ON_PICTURE_HOVER),
                rgba(theme::ON_PICTURE_PRESSED),
                theme::TEXT,
            ),
            Self::Plain => (
                rgb(theme::RAISED),
                rgb(theme::LIT),
                rgb(theme::PRESSED),
                theme::TEXT,
            ),
            Self::Wrong => (
                rgb(theme::WRONG),
                rgb(theme::WRONG_OVER),
                rgb(theme::WRONG_PRESSED),
                theme::INK,
            ),
        }
    }
}

/// How high a button is, in points.
pub const BUTTON: f32 = 44.;

/// A button, empty: the screen gives it its sign and words, and what a click on it does.
pub fn button(id: impl Into<ElementId>, fill: Fill) -> Stateful<Div> {
    let (ground, over, held, text) = fill.colours();
    div()
        .id(id)
        .relative()
        .flex_none()
        .h(sized(BUTTON))
        .px(sized(20.))
        .flex()
        .items_center()
        .justify_center()
        .gap(sized(8.))
        .rounded(sized(8.))
        .bg(ground)
        .text_color(rgb(text))
        .font_weight(FontWeight::BOLD)
        .cursor_pointer()
        .hover(move |style| style.bg(over))
        .active(move |style| style.bg(held))
}

/// A round one, for a sign alone.
pub fn round(id: impl Into<ElementId>, fill: Fill) -> Stateful<Div> {
    button(id, fill)
        .w(sized(BUTTON))
        .px(sized(0.))
        .rounded_full()
}

/// A sign to click that stands on a picture or in a bar, with no fill until the pointer is
/// on it. `points` is how wide and high it is to hit.
pub fn sign(id: impl Into<ElementId>, icon: Icon, points: f32) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .size(sized(sign_room(points)))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_color(rgb(theme::TEXT))
        .cursor_pointer()
        .hover(|style| style.bg(rgba(theme::ON_PICTURE_HOVER)))
        .active(|style| style.bg(rgba(theme::ON_PICTURE_PRESSED)))
        .child(icon.sized(points * 0.5, theme::TEXT))
}

/// How wide and high a [`sign`] of `points` is to hit. A finger needs a button's room to
/// land on: the sign is drawn as big as it was, in more.
pub fn sign_room(points: f32) -> f32 {
    if platform::by_finger() {
        points.max(BUTTON)
    } else {
        points
    }
}

/// How thick the line around the selection is, and how far off what it is around.
const RING: f32 = 3.;

/// As a screen last asked `selecting`: what draws the selection here goes by it.
static SELECTING: AtomicBool = AtomicBool::new(true);

/// Where a finger is the pointer: a key other than the one that goes back was pressed, and
/// nothing was touched since.
static KEYED: AtomicBool = AtomicBool::new(false);

/// A phone's own way back comes as the key that goes back, and is no keyboard: it brings
/// no selection that was not there. Nor does the key that is none, which a player types
/// to put the pointer away. Asked for once, as a program starts.
pub fn watch_back(cx: &mut App) {
    cx.intercept_keystrokes(|event, window, _| {
        let key = event.keystroke.key.as_str();
        // The window may have been drawn for this key already, before it was known which.
        if key != "escape" && key != crate::pad::AWAY && !KEYED.swap(true, Ordering::Relaxed) {
            window.refresh();
        }
    })
    .detach();
}

/// Whether there is a selection to see, which goes where the pointer is: not while a
/// finger is what points (docs/decisions/0087). What is touched is what is meant, and a
/// finger drawn over a screen to move it means nothing it passes. Where a finger is the
/// pointer always, a phone, the selection is there from a key's or a controller's press
/// until the next touch.
///
/// A screen asks as it is drawn, and `ring`, `ringed` and `row` leave the selection out
/// while the answer is no; what the pointer comes over asks before it takes the selection.
pub fn selecting(window: &Window) -> bool {
    let selecting = if platform::by_finger() {
        if !window.last_input_was_keyboard() {
            KEYED.store(false, Ordering::Relaxed);
        }
        window.last_input_was_keyboard() && KEYED.load(Ordering::Relaxed)
    } else {
        !window.last_input_was_touch()
    };
    SELECTING.store(selecting, Ordering::Relaxed);
    selecting
}

/// The line around what the selection is on: white, a little off it. It is the last child
/// of what it is around, which has to be `relative` and gives its own `radius`.
pub fn ring(radius: f32) -> Div {
    let off = sized(-2. * RING);
    div()
        .when(!SELECTING.load(Ordering::Relaxed), Div::invisible)
        .absolute()
        .top(off)
        .bottom(off)
        .left(off)
        .right(off)
        .rounded(sized(radius + 2. * RING))
        .border(sized(RING))
        .border_color(rgb(theme::WHITE))
}

/// `thing` with the line around it while the selection is `on` it.
pub fn ringed<E: ParentElement + Styled>(thing: E, on: bool, radius: f32) -> E {
    let thing = thing.relative();
    if on { thing.child(ring(radius)) } else { thing }
}

/// One of several places by its name, side by side: a library in the bar at the top, a
/// section of a screen. Three blocks stand under the one the user is `on`.
pub fn place(id: impl Into<ElementId>, name: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let (weight, colour) = if on {
        (FontWeight::SEMIBOLD, theme::TEXT)
    } else {
        (FontWeight::MEDIUM, theme::TEXT_SOFT)
    };
    div()
        .id(id)
        .relative()
        .flex_none()
        .px(sized(12.))
        .py(sized(8.))
        .rounded(sized(8.))
        .text_size(sized(15.))
        .font_weight(weight)
        .text_color(rgb(colour))
        .cursor_pointer()
        .hover(|style| style.bg(rgba(theme::ROW_LIT)).text_color(rgb(theme::TEXT)))
        .active(|style| style.bg(rgba(theme::ROW_PRESSED)))
        .child(name.into())
        .children(on.then(|| {
            div()
                .absolute()
                .left(sized(12.))
                .bottom(sized(1.))
                .flex()
                .gap(sized(3.))
                .children((0..3).map(|_| div().size(sized(4.)).bg(rgb(theme::VOLT))))
        }))
}

/// A panel over a screen: a menu, a list to pick from, a dialog.
pub fn panel() -> Div {
    div()
        .p(sized(8.))
        .rounded(sized(14.))
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::LINE))
        .shadow(vec![BoxShadow {
            color: rgba(theme::SHADOW).into(),
            offset: point(px(0.), px(20.)),
            blur_radius: px(48.),
            spread_radius: px(0.),
            inset: false,
        }])
}

/// A row of a panel or of a list: something to pick. `on` is where the selection is.
pub fn row(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .flex_none()
        .min_h(sized(BUTTON))
        .px(sized(12.))
        .py(sized(6.))
        .flex()
        .items_center()
        .gap(sized(12.))
        .rounded(sized(8.))
        .text_color(rgb(theme::TEXT))
        .cursor_pointer()
        .when(on && SELECTING.load(Ordering::Relaxed), |row| {
            row.bg(rgba(theme::ROW_LIT))
        })
        .hover(|style| style.bg(rgba(theme::ROW_LIT)))
        .active(|style| style.bg(rgba(theme::ROW_PRESSED)))
}

/// One of the few places of a bar along the bottom of a narrow window: a sign over its
/// name, as wide as its share of the bar and as high as a button, which leaves the line
/// around the one the keys are on its room. White where the user is `on` it, with the
/// three blocks a place has.
pub fn tab(
    id: impl Into<ElementId>,
    sign: impl IntoElement,
    name: &'static str,
    on: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_1()
        .min_w_0()
        .h(sized(BUTTON))
        .mx(sized(6.))
        .rounded(sized(8.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(sized(3.))
        .text_size(sized(12.))
        .font_weight(if on {
            FontWeight::BOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(rgb(if on { theme::TEXT } else { theme::TEXT_QUIET }))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT)))
        .active(|style| style.bg(rgba(theme::ROW_PRESSED)))
        .child(sign)
        .child(name)
        .children(on.then(|| {
            div()
                .absolute()
                .top(sized(-6.))
                .flex()
                .gap(sized(3.))
                .children((0..3).map(|_| div().size(sized(4.)).bg(rgb(theme::VOLT))))
        }))
}

/// What stands at the end of a row: pushed there, and quiet.
pub fn row_end() -> Div {
    div()
        .ml_auto()
        .flex_none()
        .flex()
        .items_center()
        .gap(sized(8.))
        .text_color(rgb(theme::TEXT_QUIET))
}

/// The name over a group of rows.
pub fn group(name: impl Into<SharedString>) -> Div {
    div()
        .px(sized(12.))
        .pt(sized(12.))
        .pb(sized(4.))
        .text_size(sized(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(theme::TEXT_QUIET))
        .child(name.into())
}

/// A line between groups of rows.
pub fn rule() -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .mx(sized(12.))
        .my(sized(6.))
        .bg(rgb(theme::LINE))
}

/// Something that is on or off, as a row's end shows it. Off, it is a grey no row is,
/// lit or not, with a white knob: it has to show on the row the selection is on.
pub fn switch(on: bool) -> Div {
    div()
        .flex_none()
        .w(sized(40.))
        .h(sized(24.))
        .p(sized(3.))
        .rounded_full()
        .flex()
        .when(on, |switch| switch.justify_end())
        .bg(rgb(if on { theme::VOLT } else { theme::LINE_STRONG }))
        .child(div().size(sized(18.)).rounded_full().bg(rgb(if on {
            theme::INK
        } else {
            theme::TEXT
        })))
}

/// Something to press that narrows or orders what is shown, and says what it is set to.
/// `on` while it narrows.
pub fn chip(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .h(sized(36.))
        .px(sized(14.))
        .flex()
        .items_center()
        .gap(sized(8.))
        .rounded_full()
        .text_size(sized(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .map(|chip| {
            if on {
                chip.bg(rgba(theme::VOLT_WASH)).text_color(rgb(theme::VOLT))
            } else {
                chip.bg(rgb(theme::RAISED))
                    .text_color(rgb(theme::TEXT))
                    .hover(|style| style.bg(rgb(theme::LIT)))
                    .active(|style| style.bg(rgb(theme::PRESSED)))
            }
        })
}

/// A word in a thin frame beside a title: how it is rated, how sharp it is.
pub fn badge(word: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(sized(6.))
        .rounded(sized(4.))
        .border_1()
        .border_color(rgb(theme::LINE_STRONG))
        .text_size(sized(12.))
        .line_height(sized(20.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(theme::TEXT_SOFT))
        .child(word.into())
}

/// The mark of what is new, on a picture.
pub fn fresh() -> Div {
    div()
        .flex_none()
        .px(sized(6.))
        .rounded(sized(4.))
        .bg(rgb(theme::VOLT))
        .text_size(sized(11.))
        .line_height(sized(18.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(theme::INK))
        .child("NEW")
}

/// The mark of what was watched, on a picture.
pub fn seen() -> Div {
    div()
        .flex_none()
        .size(sized(22.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(theme::VOLT))
        .text_color(rgb(theme::INK))
        .child(Icon::Check.sized(14., theme::INK))
}

/// How many of something are still to watch, on a picture.
pub fn count(many: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .min_w(sized(22.))
        .h(sized(22.))
        .px(sized(5.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(theme::WHITE))
        .text_size(sized(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(theme::INK))
        .child(many.into())
}

/// How far something was played: `part` of it, from nothing to one.
pub fn progress(part: f32) -> Div {
    div()
        .h(sized(4.))
        .rounded_full()
        .overflow_hidden()
        .bg(rgba(theme::TRACK))
        .child(
            div()
                .h_full()
                .w(relative(part.clamp(0., 1.)))
                .bg(rgb(theme::VOLT)),
        )
}

/// An edge of a picture, for [`scrim`].
#[derive(Clone, Copy)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// What darkens a picture towards `edge` for what is read there: `dark` at that edge and
/// `clear`, the same colour with nothing of it left, at the other.
pub fn scrim(edge: Edge, dark: Rgba, clear: Rgba) -> Background {
    // The angle is the way the gradient goes, as a page has it: 0 is up.
    let angle = match edge {
        Edge::Bottom => 0.,
        Edge::Left => 90.,
        Edge::Top => 180.,
        Edge::Right => 270.,
    };
    linear_gradient(
        angle,
        linear_color_stop(dark, 0.),
        linear_color_stop(clear, 1.),
    )
}

/// A colour with only `part` of it left, from nothing to one: for what fades.
pub fn faded(colour: u32, part: f32) -> Rgba {
    Rgba {
        a: part,
        ..rgb(colour)
    }
}
