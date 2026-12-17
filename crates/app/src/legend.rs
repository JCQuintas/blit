//! The line that says what to press where the user is: a controller's buttons, in the words
//! of the one last used, or the keys while none is in use (docs/decisions/0057).

use gpui::{App, Div, div, prelude::*, rgb, rgba};

use crate::{pad, theme};

/// What is pressed, and what that does, in the order they are to be read.
pub type Pairs = Vec<(String, String)>;

/// `buttons` once a controller has been used, `keys` until then and again once a key of a
/// keyboard is pressed.
pub fn pairs(buttons: &[(pad::Button, &str)], keys: &[(&str, &str)], cx: &App) -> Pairs {
    let owned = |press: &str, what: &str| (press.to_owned(), what.to_owned());
    match cx.try_global::<pad::InUse>() {
        Some(in_use) => buttons
            .iter()
            .map(|(button, what)| owned(in_use.0.label(*button), what))
            .collect(),
        None => keys.iter().map(|(key, what)| owned(key, what)).collect(),
    }
}

/// The line itself: each thing to press as a key's cap, and beside it what it does.
pub fn line(buttons: &[(pad::Button, &str)], keys: &[(&str, &str)], cx: &App) -> Div {
    let of_buttons = cx.try_global::<pad::InUse>().is_some();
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
        .items_center()
        .gap_3()
        .text_sm()
        .children(
            pairs(buttons, keys, cx)
                .into_iter()
                .map(|(press, what)| pair(press, what)),
        )
}

/// One of them: what is pressed, as a cap, and beside it what that does.
pub fn pair(press: impl Into<gpui::SharedString>, what: impl Into<gpui::SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .child(cap(press))
        .child(div().text_color(rgb(theme::TEXT_QUIET)).child(what.into()))
}

/// A key or a button by its name, drawn as one.
pub fn cap(press: impl Into<gpui::SharedString>) -> Div {
    div()
        .px_1()
        .rounded_sm()
        .border_1()
        .border_color(rgb(theme::LINE_STRONG))
        .text_color(rgb(theme::TEXT_SOFT))
        .child(press.into())
}

/// The same on a button filled with the accent, where a grey cap is hard to read.
pub fn cap_on_fill(press: impl Into<gpui::SharedString>) -> Div {
    cap(press)
        .border_color(rgba(theme::ON_FILL_LINE))
        .text_color(rgb(theme::WHITE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn the_line_is_of_keys_until_a_controller_is_used(cx: &mut TestAppContext) {
        let buttons = [(pad::Button::Accept, "open")];
        let keys = [("enter", "open"), ("/", "search")];
        cx.update(|cx| {
            let said = pairs(&buttons, &keys, cx);
            assert_eq!(said.len(), 2);
            assert_eq!(said[1], ("/".to_owned(), "search".to_owned()));
            cx.set_global(pad::InUse(pad::Kind::Nintendo));
            assert_eq!(
                pairs(&buttons, &keys, cx),
                [("A".to_owned(), "open".to_owned())]
            );
        });
    }
}
