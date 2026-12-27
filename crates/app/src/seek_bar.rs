//! The seek bar: where playback is, and a way to say where it should go.
//!
//! Its own view with its own state, because the position is the one thing that changes several
//! times a second (docs/decisions/0004).

use crate::size::{sized, times};
use crate::source::Previews;
use crate::theme;
use domain::QueueId;
use gpui::{
    Bounds, Context, DispatchPhase, Div, EventEmitter, Image, ImageFormat, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, WeakEntity, Window, canvas,
    div, img, prelude::*, px, relative, rgb, rgba,
};
use std::{collections::HashMap, sync::Arc, time::Duration};

pub(crate) struct SeekBar {
    position: Duration,
    duration: Option<Duration>,
    /// How far along the bar the pointer is, 0 to 1, while it is held down on it.
    drag: Option<f32>,
    /// The same while the pointer is over the bar, held down or not.
    hover: Option<f32>,
    /// How wide the bar was when the pointer last did something on it.
    width: Pixels,
    /// Small pictures of moments of what plays, and the entry of the queue they are of.
    previews: Option<(QueueId, Previews)>,
    /// Their sheets as far as asked for, by number: `None` while one is on its way, and for
    /// good where it could not be had.
    sheets: HashMap<u32, Option<Arc<Image>>>,
    /// Sheets nobody wants any more, to be let go of at the next drawing.
    stale: Vec<Arc<Image>>,
}

/// The room the time under the pointer is centred in.
const POINTED_WIDTH: f32 = 64.;

/// How wide the picture of the moment under the pointer is shown, and the edge around it.
const PICTURE_WIDTH: f32 = 160.;
const PICTURE_EDGE: f32 = 2.;

/// How many sheets of small pictures are kept at once. Decoded, a hundred pictures 320 wide
/// are some 23 MB.
const KEPT_SHEETS: usize = 3;

/// Where the user asked playback to go.
pub(crate) struct SeekTo(pub Duration);

impl EventEmitter<SeekTo> for SeekBar {}

impl SeekBar {
    pub(crate) fn new() -> Self {
        Self {
            position: Duration::ZERO,
            duration: None,
            drag: None,
            hover: None,
            width: px(0.),
            previews: None,
            sheets: HashMap::new(),
            stale: Vec::new(),
        }
    }

    /// Says which small pictures go with what plays now, if any. The entry of the queue
    /// tells one lot from the next.
    pub(crate) fn set_previews(
        &mut self,
        previews: Option<(QueueId, Previews)>,
        cx: &mut Context<Self>,
    ) {
        let of = |previews: &Option<(QueueId, Previews)>| previews.as_ref().map(|(of, _)| *of);
        if of(&self.previews) != of(&previews) {
            let sheets = self.sheets.drain();
            self.stale.extend(sheets.filter_map(|(_, sheet)| sheet));
            self.previews = previews;
            cx.notify();
        }
    }

    /// Has the sheet with the picture of the moment pointed at fetched, unless it was asked
    /// for before.
    fn want_sheet(&mut self, cx: &mut Context<Self>) {
        let Some((of, previews)) = &self.previews else {
            return;
        };
        let pointed = self.pointed_at();
        let Some((sheet, ..)) = pointed.and_then(|time| previews.thumbnails.at(time)) else {
            return;
        };
        if self.sheets.contains_key(&sheet) {
            return;
        }
        let (of, fetching) = (*of, (previews.sheet)(sheet));
        self.sheets.insert(sheet, None);
        cx.spawn(async move |this, cx| {
            let fetched = fetching.await;
            this.update(cx, |this, cx| {
                if this.previews.as_ref().map(|(of, _)| *of) != Some(of) {
                    return;
                }
                match fetched {
                    Ok(encoded) => {
                        let image = Image::from_bytes(ImageFormat::Jpeg, encoded);
                        this.keep(sheet, Arc::new(image));
                        cx.notify();
                    }
                    // It stays asked for, so it is not tried again for this item.
                    Err(problem) => {
                        log::warn!("a sheet of small pictures could not be fetched: {problem}");
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Keeps a sheet that was fetched, and of the others only the nearest.
    fn keep(&mut self, sheet: u32, image: Arc<Image>) {
        self.sheets.insert(sheet, Some(image));
        let fetched = self.sheets.iter().filter(|(_, image)| image.is_some());
        let mut fetched: Vec<u32> = fetched.map(|(number, _)| *number).collect();
        fetched.sort_by_key(|number| number.abs_diff(sheet));
        for far in fetched.into_iter().skip(KEPT_SHEETS) {
            self.stale.extend(self.sheets.remove(&far).flatten());
        }
    }

    /// The picture of the moment `time`, which the pointer is at `at` of the way along the
    /// bar, once its sheet is here.
    fn picture(&self, at: f32, time: Duration, times: f32) -> Option<Div> {
        let (_, previews) = self.previews.as_ref()?;
        let shown = previews.thumbnails;
        let (sheet, column, row) = shown.at(time)?;
        let image = self.sheets.get(&sheet)?.clone()?;
        let height = PICTURE_WIDTH * shown.height as f32 / shown.width as f32;
        // Around the pointer, and no further out than the bar's ends.
        // In the lengths this is written in, which the window may draw bigger.
        let (bar, outer) = (
            f32::from(self.width) / times,
            PICTURE_WIDTH + 2. * PICTURE_EDGE,
        );
        let left = (bar * at - outer / 2.).clamp(0., (bar - outer).max(0.));
        Some(
            div()
                .absolute()
                .bottom(sized(52.))
                .left(sized(left))
                .p(sized(PICTURE_EDGE))
                .rounded(sized(8.))
                .bg(rgb(theme::WHITE))
                .debug_selector(|| "seek-picture".to_owned())
                .child(
                    // A window onto the sheet, which is moved so that the one picture shows.
                    div()
                        .relative()
                        .w(sized(PICTURE_WIDTH))
                        .h(sized(height))
                        .rounded(sized(6.))
                        .overflow_hidden()
                        .child(
                            img(image)
                                .absolute()
                                .left(sized(-(column as f32) * PICTURE_WIDTH))
                                .top(sized(-(row as f32) * height))
                                .w(sized(shown.columns as f32 * PICTURE_WIDTH))
                                .h(sized(shown.rows as f32 * height))
                                .object_fit(ObjectFit::Fill),
                        ),
                ),
        )
    }

    pub(crate) fn set(
        &mut self,
        position: Duration,
        duration: Option<Duration>,
        cx: &mut Context<Self>,
    ) {
        if (self.position, self.duration) != (position, duration) {
            self.position = position;
            self.duration = duration;
            cx.notify();
        }
    }

    /// Whether the pointer is held down on the bar.
    pub(crate) fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The time the pointer points at on the bar: where a click would go, or where letting
    /// go would.
    pub(crate) fn pointed_at(&self) -> Option<Duration> {
        let at = self.drag.or(self.hover)?;
        Some(self.length()?.mul_f32(at))
    }

    /// For a scripted check: the time said above the pointer, and whether the picture of
    /// that moment shows with it.
    pub(crate) fn pointing(&self) -> Option<String> {
        let (at, time) = self.drag.or(self.hover).zip(self.pointed_at())?;
        let picture = self
            .picture(at, time, 1.)
            .map_or("", |_| " with its picture");
        Some(format!("{}{picture}", clock(time)))
    }

    /// The length of what plays, if it has one that can be sought in.
    fn length(&self) -> Option<Duration> {
        self.duration.filter(|duration| !duration.is_zero())
    }
}

/// A time as `m:ss`, or `h:mm:ss` from an hour on.
pub(crate) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// How tall a line to drag is to the pointer, which is more than is drawn of it; and to
/// a finger, as tall as a button.
pub(crate) fn line_height() -> f32 {
    if platform::by_finger() {
        crate::parts::BUTTON
    } else {
        20.
    }
}

/// A line to drag, `filled` of the way from its left end in `colour`, with a knob there if
/// `knob`. It fills what it is put in, which is [`line_height`] tall, and is drawn along
/// the middle of that.
pub(crate) fn line(filled: f32, knob: bool, colour: u32) -> Div {
    let middle = line_height() / 2.;
    let line = || {
        div()
            .absolute()
            .top(sized(middle - 2.5))
            .left_0()
            .h(sized(5.))
            .rounded_full()
    };
    div()
        .absolute()
        .size_full()
        // The line is told from a bright picture by what is dark around it.
        .child(
            line()
                .top(sized(middle - 3.5))
                .right_0()
                .h(sized(7.))
                .bg(rgba(theme::SHADE)),
        )
        .child(line().right_0().bg(rgba(theme::TRACK)))
        .child(line().w(relative(filled)).bg(rgb(colour)))
        .children(knob.then(|| {
            div()
                .absolute()
                .top(sized(middle - 8.))
                .left(relative(filled))
                .ml(sized(-8.))
                .size(sized(16.))
                .rounded_full()
                .bg(rgb(theme::WHITE))
                .shadow_md()
        }))
}

/// How far along a bar a pointer at `x` is, 0 to 1. Beside the bar counts as its nearer end.
pub(crate) fn fraction_at(x: Pixels, bar: Bounds<Pixels>) -> f32 {
    if bar.size.width <= px(0.) {
        return 0.;
    }
    ((x - bar.origin.x) / bar.size.width).clamp(0., 1.)
}

/// Listens to the pointer for one frame's bar. Moves and the release are followed all over the
/// window, so a drag that leaves the bar goes on.
fn follow_pointer(
    bar: Bounds<Pixels>,
    length: Duration,
    view: WeakEntity<SeekBar>,
    window: &mut Window,
) {
    let pressed = view.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && bar.contains(&event.position)
        {
            let at = fraction_at(event.position.x, bar);
            pressed
                .update(cx, |this, cx| {
                    this.drag = Some(at);
                    this.width = bar.size.width;
                    this.want_sheet(cx);
                    cx.notify();
                })
                .ok();
        }
    });
    let moved = view.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        // The release can be lost, for one when it happens over another window.
        let at = event.dragging().then(|| fraction_at(event.position.x, bar));
        let over = bar
            .contains(&event.position)
            .then(|| fraction_at(event.position.x, bar));
        moved
            .update(cx, |this, cx| {
                let dragged = this.drag.is_some() && this.drag != at;
                if dragged {
                    this.drag = at;
                }
                if dragged || this.hover != over {
                    this.hover = over;
                    this.width = bar.size.width;
                    this.want_sheet(cx);
                    cx.notify();
                }
            })
            .ok();
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
            return;
        }
        let at = fraction_at(event.position.x, bar);
        view.update(cx, |this, cx| {
            if this.drag.take().is_some() {
                cx.emit(SeekTo(length.mul_f32(at)));
                cx.notify();
            }
        })
        .ok();
    });
}

impl Render for SeekBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for image in self.stale.drain(..) {
            // What GPUI drew from, and what it decoded to draw it.
            if let Some(decoded) = image.clone().get_render_image(window, cx) {
                cx.drop_image(decoded, Some(window));
            }
            image.remove_asset(cx);
        }
        let length = self.length();
        // While the pointer is held down the bar shows where it would go, not where it is.
        let shown = match (self.drag, length) {
            (Some(at), Some(length)) => length.mul_f32(at),
            _ => self.position,
        };
        let filled = length.map_or(0., |length| {
            (shown.as_secs_f32() / length.as_secs_f32()).clamp(0., 1.)
        });
        let view = cx.weak_entity();
        let label = || {
            div()
                .flex_none()
                .min_w(sized(44.))
                .text_size(sized(13.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_SOFT))
        };
        // The time under the pointer, said above it.
        let pointed = self.drag.or(self.hover).zip(self.pointed_at());
        let times = times(window);
        let picture = pointed.and_then(|(at, time)| self.picture(at, time, times));
        let pointed = pointed.map(|(at, time)| {
            // Around the pointer, and no further out than the bar's ends, as the picture.
            let bar = f32::from(self.width) / times;
            let left = (bar * at - POINTED_WIDTH / 2.).clamp(0., (bar - POINTED_WIDTH).max(0.));
            div()
                .absolute()
                .bottom(sized(26.))
                .left(sized(left))
                .w(sized(POINTED_WIDTH))
                .flex()
                .justify_center()
                .debug_selector(|| "seek-time".to_owned())
                .child(
                    div()
                        .px(sized(8.))
                        .rounded(sized(4.))
                        .bg(rgba(theme::SCRIM_PLAYER))
                        .text_size(sized(13.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT))
                        .child(clock(time)),
                )
        });
        div()
            .flex()
            .flex_1()
            .items_center()
            .gap(sized(14.))
            .child(label().child(clock(shown)))
            .child(
                // Taller than the line that is drawn, so it is easy to hit.
                div()
                    .id("seek-track")
                    .relative()
                    .flex_1()
                    .h(sized(line_height()))
                    .debug_selector(|| "seek-track".to_owned())
                    // Something to take hold of, where there is a length to go along.
                    .when(length.is_some(), Styled::cursor_pointer)
                    .child(line(filled, length.is_some(), theme::VOLT))
                    .children(pointed)
                    .children(picture)
                    .when_some(length, |track, length| {
                        track.child(
                            canvas(
                                |_, _, _| (),
                                move |bar, (), window, _| {
                                    follow_pointer(bar, length, view, window);
                                },
                            )
                            .absolute()
                            .size_full(),
                        )
                    }),
            )
            .child(
                label()
                    .flex()
                    .justify_end()
                    .child(length.map_or_else(|| "--:--".to_owned(), clock)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn times_read_like_a_clock() {
        assert_eq!(clock(Duration::ZERO), "0:00");
        assert_eq!(clock(Duration::from_millis(59_999)), "0:59");
        assert_eq!(clock(Duration::from_secs(61)), "1:01");
        assert_eq!(clock(Duration::from_secs(3600 + 2 * 60 + 3)), "1:02:03");
    }

    #[test]
    fn a_pointer_beside_the_bar_counts_as_its_nearer_end() {
        let bar = Bounds {
            origin: point(px(100.), px(10.)),
            size: size(px(200.), px(16.)),
        };
        assert_eq!(fraction_at(px(100.), bar), 0.);
        assert_eq!(fraction_at(px(150.), bar), 0.25);
        assert_eq!(fraction_at(px(300.), bar), 1.);
        assert_eq!(fraction_at(px(20.), bar), 0.);
        assert_eq!(fraction_at(px(900.), bar), 1.);

        let nothing = Bounds {
            origin: point(px(100.), px(10.)),
            size: size(px(0.), px(16.)),
        };
        assert_eq!(fraction_at(px(150.), nothing), 0.);
    }

    #[test]
    fn of_the_sheets_fetched_only_the_nearest_are_kept() {
        let mut bar = SeekBar::new();
        let sheet = || Arc::new(Image::from_bytes(ImageFormat::Jpeg, Vec::new()));
        let kept = |bar: &SeekBar| {
            let mut kept: Vec<u32> = bar.sheets.keys().copied().collect();
            kept.sort_unstable();
            (kept, bar.stale.len())
        };
        for number in 0..5 {
            bar.keep(number, sheet());
        }
        assert_eq!(kept(&bar), (vec![2, 3, 4], 2));
        // Back at the start, the far end goes.
        bar.keep(0, sheet());
        assert_eq!(kept(&bar), (vec![0, 2, 3], 3));
    }
}
