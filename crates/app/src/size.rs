//! How big everything is drawn (docs/decisions/0058): one of a few steps that a person
//! picks, for a screen across a room, and the subtitles' own, which goes with the screen's
//! until it is picked itself.
//!
//! A screen writes its lengths with [`sized`], which grow with the step, and the root of a
//! window calls [`fit`] as it draws. Arithmetic on the window's size divides it by
//! [`times`] first, and goes on in the lengths the screen was written in.

use std::rc::Rc;

use futures::{StreamExt as _, channel::mpsc};
use gpui::{App, Div, Global, Rems, Window, div, prelude::*, px, rems, rgb};
use platform::storage::KvStore;

use crate::theme;

/// How many steps there are to pick from.
pub const STEPS: usize = 6;

/// How many times as big as at first each step draws the screens. The last is for a screen
/// of twice as many dots each way that the system does not scale.
const SCREEN: [f32; STEPS] = [1., 1.25, 1.5, 2., 2.5, 3.];

/// And the subtitles, which a player sizes by the picture's height before this: a twentieth
/// of it at first, mpv's and a browser's alike.
const SUBTITLES: [f32; STEPS] = [1., 1.15, 1.3, 1.5, 1.75, 2.];

/// The smallest window the screens are laid out for. Nothing is drawn bigger than as if the
/// window were this small: a step picked for a television does not leave a window on a
/// desk with one card and half a list.
const LEAST: (f32, f32) = (640., 360.);

/// And how high it has to be for a screen that needs more: a form with all its fields and
/// what it offers over them, or a board of keys to type with under what is typed into, the
/// line under it that says what the buttons do too.
const LEAST_TALL: f32 = 520.;

/// A window less wide than this, in the lengths the screens are written in, is a narrow
/// one: a phone held upright, or a window made small on a desk. A screen has less around
/// it there, and what stood side by side stands one under the other.
pub const NARROW: f32 = 640.;

/// The least a narrow window's screens are laid out for (tried at 280), and how many times
/// as big the last step draws them at most. Their cards go by the window's width, so it is
/// what is written and what is pressed that grows.
const LEAST_NARROW: f32 = 300.;
const MOST_NARROW: f32 = 1.5;

/// How far from the edges of a window `width` wide a screen begins. A narrow one has
/// none to spare.
pub fn edge(width: f32) -> f32 {
    if width < NARROW { 16. } else { 48. }
}

/// What a length of 1 is in the framework's own unit, which is 16 pixels until [`fit`].
const UNIT: f32 = 16.;

/// The steps picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    screen: usize,
    /// `None` until somebody picks one for them: the screen's until then.
    subtitles: Option<usize>,
}

impl Global for Sizes {}

impl Sizes {
    pub fn screen(self) -> usize {
        self.screen
    }

    /// The subtitles' step: their own, or the screen's.
    pub fn subtitles(self) -> usize {
        self.subtitles.unwrap_or(self.screen)
    }

    /// Whether the subtitles have a step of their own.
    pub fn subtitles_own(self) -> bool {
        self.subtitles.is_some()
    }

    /// How many times as big as a player draws them by itself the subtitles are to be.
    pub fn subtitle_scale(self) -> f32 {
        SUBTITLES[self.subtitles().min(STEPS - 1)]
    }

    /// As it is kept between runs: the screen's step, and the subtitles' after it if they
    /// have their own.
    pub fn kept(self) -> String {
        match self.subtitles {
            Some(subtitles) => format!("{} {subtitles}", self.screen),
            None => self.screen.to_string(),
        }
    }

    /// From what [`Sizes::kept`] wrote. Whatever else is there counts as nothing picked.
    pub fn from_kept(text: &str) -> Self {
        let mut steps = text
            .split_whitespace()
            .map(|step| step.parse().ok().filter(|step| *step < STEPS));
        Self {
            screen: steps.next().flatten().unwrap_or(0),
            subtitles: steps.next().flatten(),
        }
    }
}

/// Under what the sizes picked are kept.
const KEPT: &str = "sizes";

/// Takes the sizes an earlier run kept in `values`, and keeps there whatever is picked
/// from then on. Until they are read, everything is drawn as at first.
pub fn keep(values: impl KvStore + 'static, cx: &mut App) {
    cx.spawn(async move |cx| {
        match values.get(KEPT).await {
            Ok(Some(kept)) => cx.update(|cx| pick(Sizes::from_kept(&kept), cx)),
            Ok(None) => {}
            Err(problem) => log::warn!("the sizes picked before could not be read: {problem}"),
        }
        let (changed, mut changes) = mpsc::unbounded();
        cx.update(|cx| {
            cx.observe_global::<Sizes>(move |cx| {
                changed.unbounded_send(picked(cx)).ok();
            })
            .detach();
        });
        while let Some(sizes) = changes.next().await {
            if let Err(problem) = values.set(KEPT, &sizes.kept()).await {
                log::warn!("the sizes were not kept: {problem}");
            }
        }
    })
    .detach();
}

/// What is picked now.
pub fn picked(cx: &App) -> Sizes {
    cx.try_global::<Sizes>().copied().unwrap_or_default()
}

/// Picks anew, and has every window drawn again.
pub fn pick(sizes: Sizes, cx: &mut App) {
    cx.set_global(sizes);
    cx.refresh_windows();
}

/// The screen's step becomes `step`.
pub fn pick_screen(step: usize, cx: &mut App) {
    let screen = step.min(STEPS - 1);
    pick(
        Sizes {
            screen,
            ..picked(cx)
        },
        cx,
    );
}

/// The subtitles' step becomes `step`, or the screen's again for `None`.
pub fn pick_subtitles(step: Option<usize>, cx: &mut App) {
    let subtitles = step.map(|step| step.min(STEPS - 1));
    pick(
        Sizes {
            subtitles,
            ..picked(cx)
        },
        cx,
    );
}

/// The step one `up` or one down from `step`, and no further than the ends.
pub fn beside(step: usize, up: bool) -> usize {
    if up {
        (step + 1).min(STEPS - 1)
    } else {
        step.saturating_sub(1)
    }
}

/// The step after `step`, and the first one after the last: for one key that goes through
/// them all.
pub fn after(step: usize) -> usize {
    (step + 1) % STEPS
}

/// Has the window draw at the step picked for the screen, as far as it has room: less of it
/// for a `tall` screen, a form or one with a board of keys. For the root of a window, as it
/// draws.
pub fn fit(window: &mut Window, tall: bool, cx: &App) {
    let size = window.viewport_size();
    let (width, height) = (f32::from(size.width), f32::from(size.height));
    let times = scale(picked(cx).screen, width, height, tall);
    window.set_rem_size(px(UNIT * times));
}

/// How many times as big as at first a window `width` by `height` draws at `step`.
fn scale(step: usize, width: f32, height: f32, tall: bool) -> f32 {
    let step = step.min(STEPS - 1);
    // A narrow window, a phone held upright, has no room for a television's steps and
    // is laid out for less than the least window: its steps are spread over the room it
    // has, so that each of them does something there. By its width alone: a phone's
    // keyboard takes of its height, and nothing is to shrink while somebody types.
    if width < NARROW {
        let room = (width / LEAST_NARROW).clamp(1., MOST_NARROW);
        return 1. + (room - 1.) * step as f32 / (STEPS - 1) as f32;
    }
    let high = if tall { LEAST_TALL } else { LEAST.1 };
    let room = (width / LEAST.0).min(height / high);
    SCREEN[step].min(room).max(1.)
}

/// A length that grows with the step: `points` pixels at the first.
pub fn sized(points: f32) -> Rems {
    rems(points / UNIT)
}

/// How many times as big as at the first step the window draws now.
pub fn times(window: &Window) -> f32 {
    window.rem_size() / px(UNIT)
}

/// The steps side by side to pick one of, each a block as the marks are made of, lit up to
/// the one that is picked: `at`. A click on one tells `pick` which, and goes no further.
pub fn steps(
    name: &'static str,
    at: usize,
    pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Div {
    let pick = Rc::new(pick);
    div()
        .flex_none()
        .flex()
        .items_center()
        .debug_selector(move || name.to_owned())
        .children((0..STEPS).map(|step| {
            let pick = pick.clone();
            // Higher and wider than its block, to be easy to hit.
            div()
                .id((name, step))
                .h(sized(22.))
                .px(sized(1.5))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(
                    div()
                        .size(sized(10.))
                        .rounded(sized(2.))
                        // The ones not lit stand out from a list over a picture too.
                        .bg(rgb(if step <= at {
                            theme::VOLT
                        } else {
                            theme::PRESSED
                        })),
                )
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    pick(&step, window, cx);
                })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[test]
    fn what_is_kept_comes_back_and_anything_else_is_nothing_picked() {
        let own = Sizes {
            screen: 3,
            subtitles: Some(1),
        };
        assert_eq!(own.kept(), "3 1");
        assert_eq!(Sizes::from_kept(&own.kept()), own);
        let with = Sizes {
            screen: 2,
            subtitles: None,
        };
        assert_eq!(with.kept(), "2");
        assert_eq!(Sizes::from_kept(&with.kept()), with);
        for text in ["", "big", "9", "-1", "6 6"] {
            assert_eq!(Sizes::from_kept(text), Sizes::default(), "{text:?}");
        }
        // A step for the subtitles that there is not leaves them with the screen.
        assert_eq!(Sizes::from_kept("2 9"), with);
    }

    #[gpui::test]
    fn subtitles_go_with_the_screen_until_they_are_picked(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert_eq!(picked(cx), Sizes::default());
            assert_eq!(picked(cx).subtitle_scale(), 1.);
            pick_screen(3, cx);
            assert_eq!((picked(cx).screen(), picked(cx).subtitles()), (3, 3));
            assert!(!picked(cx).subtitles_own());
            assert_eq!(picked(cx).subtitle_scale(), SUBTITLES[3]);
            pick_subtitles(Some(1), cx);
            pick_screen(5, cx);
            assert_eq!((picked(cx).screen(), picked(cx).subtitles()), (5, 1));
            pick_subtitles(None, cx);
            assert_eq!(picked(cx).subtitles(), 5);
            // No further than there are.
            pick_screen(40, cx);
            assert_eq!(picked(cx).screen(), STEPS - 1);
        });
    }

    #[test]
    fn steps_stop_at_the_ends_and_one_key_goes_round() {
        assert_eq!(beside(0, false), 0);
        assert_eq!(beside(0, true), 1);
        assert_eq!(beside(STEPS - 1, true), STEPS - 1);
        assert_eq!(after(STEPS - 1), 0);
        assert_eq!(after(2), 3);
    }

    #[gpui::test]
    fn a_window_draws_no_bigger_than_it_has_room_for(cx: &mut TestAppContext) {
        let window = cx.add_empty_window();
        window.simulate_resize(gpui::size(px(1920.), px(1080.)));
        window.update(|window, cx| {
            fit(window, false, cx);
            assert_eq!(times(window), 1.);
            pick_screen(5, cx);
            fit(window, false, cx);
            assert_eq!(times(window), 3.);
            pick_screen(3, cx);
            fit(window, false, cx);
            assert_eq!(times(window), 2.);
        });
        // A window on a desk: as if it were the smallest the screens are laid out for.
        window.simulate_resize(gpui::size(px(960.), px(540.)));
        window.update(|window, cx| {
            fit(window, false, cx);
            assert_eq!(times(window), 1.5);
            // A board of keys takes more of the height: less big while it is there.
            fit(window, true, cx);
            assert!((times(window) - 540. / LEAST_TALL).abs() < 1e-4);
        });
        // A narrow one has no room at the first step only.
        window.simulate_resize(gpui::size(px(300.), px(300.)));
        window.update(|window, cx| {
            fit(window, true, cx);
            assert_eq!(times(window), 1.);
        });
    }

    #[test]
    fn every_step_does_something_in_a_narrow_window() {
        // A phone held upright: each step bigger than the one before, the last as big as
        // leaves the screens the least they are laid out for.
        for width in [360., 412., 430.] {
            let steps: Vec<f32> = (0..STEPS)
                .map(|step| scale(step, width, 915., false))
                .collect();
            assert_eq!(steps[0], 1.);
            assert!(
                steps.windows(2).all(|pair| pair[1] > pair[0] + 0.01),
                "{steps:?}"
            );
            assert!(
                (width / steps[STEPS - 1] - LEAST_NARROW).abs() < 0.01,
                "{width}"
            );
        }
        // Whatever its height, and whether a form is on it: a keyboard takes of both.
        assert_eq!(scale(5, 412., 400., true), scale(5, 412., 915., false));
        // No bigger than half as big again, however near to wide; and a window too
        // narrow for any of it draws as at first.
        assert_eq!(scale(5, 639., 800., false), MOST_NARROW);
        assert_eq!(scale(5, 280., 600., false), 1.);
        // A wide one goes by the steps themselves, as far as it has room.
        assert_eq!(scale(5, 1920., 1080., false), 3.);
        assert_eq!(scale(5, 960., 540., false), 1.5);
        assert_eq!(scale(5, 640., 360., false), 1.);
    }
}
