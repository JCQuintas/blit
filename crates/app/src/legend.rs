//! The line that says what to press where the user is (docs/decisions/0057, 0067). To
//! somebody at a controller it is there unasked, in the words of the controller last used:
//! there is no other way to learn its buttons from a sofa. To somebody at the keys it is
//! there when asked for, with `?`, as programs with keys have it: a key is otherwise said
//! where the pointer rests on what it does, and in the menu bar where there is one.

use gpui::{App, Div, FontWeight, actions, div, prelude::*, rgb, rgba};

use crate::{pad, size::sized, theme};

actions!(
    legend,
    [
        /// Shows what the keys do where the user is, or puts that away again.
        ShowKeys
    ]
);

/// The key that asks for what the keys do, for a screen to bind in its own context: one
/// that takes what is typed has to leave it to be typed.
pub const KEY: &str = "?";

/// There while what the keys do was asked for.
struct Asked;

impl gpui::Global for Asked {}

/// Shows what the keys do from here on, or stops showing it if it was shown.
pub fn toggle_keys(cx: &mut App) {
    if cx.has_global::<Asked>() {
        cx.remove_global::<Asked>();
    } else {
        cx.set_global(Asked);
    }
    cx.refresh_windows();
}

/// What is pressed, and what that does, in the order they are to be read.
pub type Pairs = Vec<(String, String)>;

/// `buttons` once a controller has been used and until a key of a keyboard is pressed;
/// `keys` while they are asked for; nothing otherwise.
pub fn pairs(buttons: &[(pad::Button, &str)], keys: &[(&str, &str)], cx: &App) -> Pairs {
    let owned = |press: &str, what: &str| (press.to_owned(), what.to_owned());
    match cx.try_global::<pad::InUse>() {
        Some(in_use) => buttons
            .iter()
            .map(|(button, what)| owned(in_use.0.label(*button), what))
            .collect(),
        // And last, how to put them away again.
        None if cx.has_global::<Asked>() => keys
            .iter()
            .copied()
            .chain([(KEY, "hide these")])
            .map(|(key, what)| owned(key, what))
            .collect(),
        None => Pairs::new(),
    }
}

/// The line itself: each thing to press as a key's cap, and beside it what it does. `None`
/// where there is nothing to say: nobody is at a controller and nobody asked for the keys.
pub fn line(buttons: &[(pad::Button, &str)], keys: &[(&str, &str)], cx: &App) -> Option<Div> {
    let pairs = pairs(buttons, keys, cx);
    if pairs.is_empty() {
        return None;
    }
    let of_buttons = cx.try_global::<pad::InUse>().is_some();
    Some(
        div()
            .debug_selector(move || {
                if of_buttons {
                    "pad-legend"
                } else {
                    "key-legend"
                }
                .to_owned()
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(18.))
            .px(sized(16.))
            .py(sized(8.))
            .rounded(sized(12.))
            .bg(rgba(theme::OVER))
            .border_1()
            .border_color(rgb(theme::LINE))
            .text_size(sized(13.))
            .children(pairs.into_iter().map(|(press, what)| {
                let cap = if of_buttons {
                    button(press)
                } else {
                    cap(press)
                };
                said(cap, what)
            })),
    )
}

/// The cap of `button` for something on the screen that the button does, while a
/// controller is in use. Nothing otherwise: what a key does is not written on the thing.
pub fn press(button: pad::Button, cx: &App) -> Option<Div> {
    cx.try_global::<pad::InUse>()
        .map(|in_use| self::button(in_use.0.label(button)))
}

/// The same on a button filled with white, where a light cap would not show.
pub fn press_on_fill(button: pad::Button, cx: &App) -> Option<Div> {
    cx.try_global::<pad::InUse>().map(|in_use| {
        self::button(in_use.0.label(button))
            .bg(rgb(theme::INK))
            .text_color(rgb(theme::WHITE))
    })
}

/// One of them: what is pressed, as a key's cap, and beside it what that does.
pub fn pair(press: impl Into<gpui::SharedString>, what: impl Into<gpui::SharedString>) -> Div {
    said(cap(press), what)
}

/// A cap, and beside it what pressing it does.
fn said(cap: Div, what: impl Into<gpui::SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(6.))
        .child(cap)
        .child(div().text_color(rgb(theme::TEXT_SOFT)).child(what.into()))
}

/// The base of both caps: as high as it is wide at least, the name in its middle.
fn capped(press: impl Into<gpui::SharedString>) -> Div {
    div()
        .flex_none()
        .min_w(sized(22.))
        .h(sized(22.))
        .px(sized(5.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(sized(12.))
        .font_weight(FontWeight::BOLD)
        .child(press.into())
}

/// A key by its name, drawn as one: a frame.
pub fn cap(press: impl Into<gpui::SharedString>) -> Div {
    capped(press)
        .rounded(sized(5.))
        .border_1()
        .border_color(rgb(theme::LINE_STRONG))
        .text_color(rgb(theme::TEXT))
}

/// A controller's button by its name, drawn as one: round and light.
pub fn button(press: impl Into<gpui::SharedString>) -> Div {
    capped(press)
        .rounded_full()
        .bg(rgb(theme::TEXT))
        .text_color(rgb(theme::INK))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn the_keys_are_said_when_asked_for_and_the_buttons_to_a_controller(cx: &mut TestAppContext) {
        let buttons = [(pad::Button::Accept, "open")];
        let keys = [("enter", "open"), ("/", "search")];
        cx.update(|cx| {
            // Nothing stands on a screen unasked.
            assert!(pairs(&buttons, &keys, cx).is_empty());
            assert!(line(&buttons, &keys, cx).is_none());
            assert!(press(pad::Button::Accept, cx).is_none());
            cx.set_global(Asked);
            let said = pairs(&buttons, &keys, cx);
            assert_eq!(said.len(), 3);
            assert_eq!(said[1], ("/".to_owned(), "search".to_owned()));
            assert_eq!(said[2].0, KEY);
            // A key's name is still not written on what it does.
            assert!(press(pad::Button::Accept, cx).is_none());
            cx.set_global(pad::InUse(pad::Kind::Nintendo));
            assert_eq!(
                pairs(&buttons, &keys, cx),
                [("A".to_owned(), "open".to_owned())]
            );
            assert!(press(pad::Button::Accept, cx).is_some());
        });
    }
}
