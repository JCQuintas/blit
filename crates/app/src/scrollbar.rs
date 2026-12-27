//! How far a list goes, and where in it one is: a bar at its right edge, as long as the
//! part that shows is of the whole, to take with the pointer and drag
//! (docs/decisions/0065). Nothing where everything shows.
//!
//! It reads the list's scroll handle as it is being painted, after the list: put it after
//! the list among the children of something `relative`, which [`beside`] does.

use crate::{size, theme};
use gpui::{
    App, Bounds, DispatchPhase, Div, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Position, ScrollHandle, Style, Styled as _, Window,
    div, fill, point, px, rgba, size as area,
};
use std::{cell::Cell, rc::Rc};

/// How wide the strip is that takes the pointer, and how far in from its sides the bar is.
/// A list whose rows reach its right edge leaves this much room there.
pub const WIDTH: f32 = 12.;
const INSET: f32 = 3.;
/// The bar is never shorter: something to see, and to take.
const SHORTEST: f32 = 28.;

/// `list`, which scrolls by `handle` and takes the room it is given (`flex_1`), with its
/// bar at its right edge.
pub fn beside(list: impl IntoElement, id: impl Into<ElementId>, handle: &ScrollHandle) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .relative()
        .flex()
        .flex_col()
        .child(list)
        .child(bar(id, handle))
}

/// The bar alone, for the right edge of something `relative` that holds the list before it.
pub fn bar(id: impl Into<ElementId>, handle: &ScrollHandle) -> Scrollbar {
    Scrollbar {
        id: id.into(),
        handle: handle.clone(),
    }
}

pub struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
}

/// What a bar keeps from one frame to the next.
#[derive(Default)]
struct Kept {
    /// How far below the bar's top the pointer took it, while it is held.
    held: Cell<Option<Pixels>>,
    /// The pointer is over the strip.
    over: Cell<bool>,
}

/// Scrolls so that the bar's top comes to `top`, as far as the list goes.
fn bring(handle: &ScrollHandle, strip: Bounds<Pixels>, room: Pixels, most: Pixels, top: Pixels) {
    let part = if room > px(0.) {
        ((top - strip.top()) / room).clamp(0., 1.)
    } else {
        0.
    };
    handle.set_offset(point(handle.offset().x, -(most * part)));
}

impl Element for Scrollbar {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Over the list's right edge, from its top to its bottom.
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.bottom = px(0.).into();
        style.inset.right = px(0.).into();
        style.size.width = px(WIDTH * size::times(window)).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
        // A finger draws the list itself, and where this is is where a thumb does it:
        // nothing here takes a touch.
        let bounds = if platform::by_finger() {
            Bounds::new(bounds.origin, Default::default())
        } else {
            bounds
        };
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        strip: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        let Some(id) = id else {
            return;
        };
        let kept: Rc<Kept> = window.with_element_state(id, |kept: Option<Rc<Kept>>, _| {
            let kept = kept.unwrap_or_default();
            (kept.clone(), kept)
        });
        // What shows of the list, and how much more of it there is.
        let (shows, most) = (self.handle.bounds().size.height, self.handle.max_offset().y);
        if most <= px(0.) || shows <= px(0.) {
            kept.held.set(None);
            return;
        }
        let times = size::times(window);
        let shortest = px(SHORTEST * times).min(strip.size.height);
        let length = (strip.size.height * (shows / (shows + most))).max(shortest);
        let room = strip.size.height - length;
        let at = (-self.handle.offset().y / most).clamp(0., 1.);
        let top = strip.top() + room * at;
        // Half as wide for a finger, which does not take it.
        let finger = platform::by_finger();
        let inset = px(INSET * times);
        let width = (strip.size.width - inset * 2.) / if finger { 2. } else { 1. };
        let bar = Bounds::new(
            point(strip.right() - inset - width, top),
            area(width, length),
        );
        let lit = kept.held.get().is_some() || hitbox.is_hovered(window);
        let colour = if lit { theme::BAR_LIT } else { theme::BAR };
        window.paint_quad(fill(bar, rgba(colour)).corner_radii(bar.size.width / 2.));
        if finger {
            return;
        }

        window.on_mouse_event({
            let (kept, hitbox, handle) = (kept.clone(), hitbox.clone(), self.handle.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                let ours = phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window);
                if !ours {
                    return;
                }
                // The bar is held where it was taken. Beside it, it comes to the pointer by
                // its middle first.
                let held = if bar.contains(&event.position) {
                    event.position.y - top
                } else {
                    length / 2.
                };
                kept.held.set(Some(held));
                bring(&handle, strip, room, most, event.position.y - held);
                cx.stop_propagation();
                window.refresh();
            }
        });
        window.on_mouse_event({
            let (kept, hitbox, handle) = (kept.clone(), hitbox.clone(), self.handle.clone());
            move |event: &MouseMoveEvent, phase, window, _| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                // Held, it follows the pointer wherever that goes; a release that was not
                // seen, as over another window, lets go.
                if let Some(held) = kept.held.get() {
                    if event.pressed_button == Some(MouseButton::Left) {
                        bring(&handle, strip, room, most, event.position.y - held);
                    } else {
                        kept.held.set(None);
                    }
                    window.refresh();
                }
                let over = hitbox.is_hovered(window);
                if kept.over.replace(over) != over {
                    window.refresh();
                }
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble && kept.held.take().is_some() {
                window.refresh();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        Context, InteractiveElement as _, Modifiers, Render, StatefulInteractiveElement as _,
        TestAppContext,
    };

    /// A list of twenty rows of 50 in a window that shows eight of them.
    struct Long(ScrollHandle);

    impl Render for Long {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let list = div()
                .id("list")
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(&self.0)
                .children((0..20).map(|_| div().h(px(50.)).flex_none()));
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(beside(list, "bar", &self.0))
        }
    }

    #[gpui::test]
    fn the_bar_is_where_the_list_is_and_takes_it_along(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let (_, cx) = cx.add_window_view(|_, _| Long(handle.clone()));
        cx.simulate_resize(area(px(300.), px(400.)));
        cx.run_until_parked();
        // 1000 of list in 400 of window: 600 more.
        assert_eq!(handle.max_offset().y, px(600.));
        assert_eq!(handle.offset().y, px(0.));

        // The bar is 160 long, at the top. Taken in its middle and dragged down by 120,
        // half of the 240 it has room for, the list is half way: also with the pointer
        // off the strip meanwhile.
        let grip = point(px(294.), px(80.));
        cx.simulate_mouse_down(grip, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(
            point(px(150.), px(200.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        assert_eq!(handle.offset().y, px(-300.));
        cx.simulate_mouse_up(
            point(px(150.), px(200.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        // Let go, it stays, and the pointer moves nothing.
        cx.simulate_mouse_move(point(px(150.), px(390.)), None, Modifiers::none());
        assert_eq!(handle.offset().y, px(-300.));
        // A press beside the bar brings its middle there: at the very bottom, the end.
        cx.simulate_mouse_down(
            point(px(294.), px(399.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_mouse_up(
            point(px(294.), px(399.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        assert_eq!(handle.offset().y, px(-600.));
    }
}
