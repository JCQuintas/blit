//! The seek bar: where playback is, and a way to say where it should go.
//!
//! Its own view with its own state, because the position is the one thing that changes several
//! times a second (docs/decisions/0004).

use gpui::{
    Bounds, Context, DispatchPhase, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, WeakEntity, Window, canvas, div, prelude::*, px, relative, rgb, rgba,
};
use std::time::Duration;

pub(crate) struct SeekBar {
    position: Duration,
    duration: Option<Duration>,
    /// How far along the bar the pointer is, 0 to 1, while it is held down on it.
    drag: Option<f32>,
}

/// Where the user asked playback to go.
pub(crate) struct SeekTo(pub Duration);

impl EventEmitter<SeekTo> for SeekBar {}

impl SeekBar {
    pub(crate) fn new() -> Self {
        Self {
            position: Duration::ZERO,
            duration: None,
            drag: None,
        }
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

/// How far along a bar a pointer at `x` is, 0 to 1. Beside the bar counts as its nearer end.
fn fraction_at(x: Pixels, bar: Bounds<Pixels>) -> f32 {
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
        moved
            .update(cx, |this, cx| {
                if this.drag.is_some() && this.drag != at {
                    this.drag = at;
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        let label = || div().flex_none().min_w(px(40.)).text_sm();
        div()
            .flex()
            .flex_1()
            .items_center()
            .gap_3()
            .child(label().child(clock(shown)))
            .child(
                // Taller than the line that is drawn, so it is easy to hit.
                div()
                    .relative()
                    .flex_1()
                    .h(px(16.))
                    .debug_selector(|| "seek-track".to_owned())
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .left_0()
                            .right_0()
                            .h(px(4.))
                            .rounded_full()
                            .bg(rgba(0xffffff40)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .left_0()
                            .w(relative(filled))
                            .h(px(4.))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    )
                    .when_some(length, |track, length| {
                        track
                            .child(
                                div()
                                    .absolute()
                                    .top(px(2.))
                                    .left(relative(filled))
                                    .ml(px(-6.))
                                    .size(px(12.))
                                    .rounded_full()
                                    .bg(rgb(0xffffff)),
                            )
                            .child(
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
            .child(label().child(length.map_or_else(|| "--:--".to_owned(), clock)))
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
}
