//! The form for signing in to a server: its address, a name, a password.
//!
//! GPUI has no text field to take, so there is a small one here: it takes what is typed and
//! pasted at its end and gives up its last character to backspace. No cursor to move, no
//! selection, and no composing of characters out of several keys.

use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, KeyBinding, KeyDownEvent, Stateful, Window,
    actions, div, prelude::*, px, rgb,
};

actions!(sign_in, [NextField, PreviousField, Submit, Paste]);

/// The platform's key for pasting.
const PASTE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};

/// The key context of the form.
const CONTEXT: &str = "SignIn";

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("tab", NextField, context),
        KeyBinding::new("shift-tab", PreviousField, context),
        KeyBinding::new("enter", Submit, context),
        KeyBinding::new(PASTE_KEY, Paste, context),
    ]);
}

/// The fields, in the order they are shown and gone through.
const ADDRESS: usize = 0;
const USER: usize = 1;
const PASSWORD: usize = 2;
const LABELS: [&str; 3] = ["Server address", "User name", "Password"];

/// What the user filled in and sent off.
pub(crate) struct Filled {
    pub address: String,
    pub user: String,
    pub password: String,
}

impl EventEmitter<Filled> for SignInForm {}

pub(crate) struct SignInForm {
    fields: [String; 3],
    /// Which field takes what is typed.
    current: usize,
    /// What went wrong the last time, or what is missing.
    problem: Option<String>,
    /// Sent off and not answered yet: nothing is taken meanwhile.
    busy: bool,
    focus: FocusHandle,
}

impl SignInForm {
    /// A form with the address and the name filled in as far as they are known.
    pub(crate) fn new(address: &str, user: &str, cx: &mut Context<Self>) -> Self {
        let fields = [address.to_owned(), user.to_owned(), String::new()];
        // Start where something is missing.
        let current = fields.iter().position(String::is_empty).unwrap_or(PASSWORD);
        Self {
            fields,
            current,
            problem: None,
            busy: false,
            focus: cx.focus_handle(),
        }
    }

    /// What to give the keyboard to for the form to have it.
    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The server said no, or could not be reached: the form is the user's again.
    pub(crate) fn refused(&mut self, problem: String, cx: &mut Context<Self>) {
        (self.busy, self.problem) = (false, Some(problem));
        // The password went with the attempt; it is what has to be typed again.
        self.current = PASSWORD;
        cx.notify();
    }

    /// For a scripted run: what the form shows, without the password.
    pub(crate) fn summary(&self) -> String {
        format!(
            "address={:?} user={:?} password={} busy={} problem={:?}",
            self.fields[ADDRESS],
            self.fields[USER],
            if self.fields[PASSWORD].is_empty() {
                "empty"
            } else {
                "given"
            },
            self.busy,
            self.problem
        )
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.fields.len();
        self.current = (self.current + if forward { 1 } else { count - 1 }) % count;
        cx.notify();
    }

    /// Adds text at the end of the current field. Line breaks and the like are not text for a
    /// field of one line.
    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let field = &mut self.fields[self.current];
        field.extend(text.chars().filter(|character| !character.is_control()));
        self.problem = None;
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        // Shortcuts are not typing.
        if key.modifiers.platform || key.modifiers.control {
            return;
        }
        if key.key == "backspace" {
            if !self.busy {
                self.fields[self.current].pop();
                cx.notify();
            }
        } else if let Some(typed) = &key.key_char {
            self.insert(&typed.clone(), cx);
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        // The password may be empty: some users have none.
        let missing = [ADDRESS, USER]
            .into_iter()
            .find(|field| self.fields[*field].trim().is_empty());
        if let Some(missing) = missing {
            self.current = missing;
            self.problem = Some(format!("{} is missing", LABELS[missing]));
            cx.notify();
            return;
        }
        (self.busy, self.problem) = (true, None);
        cx.emit(Filled {
            address: self.fields[ADDRESS].trim().to_owned(),
            user: self.fields[USER].trim().to_owned(),
            // Not kept here once it is on its way.
            password: std::mem::take(&mut self.fields[PASSWORD]),
        });
        cx.notify();
    }

    fn field(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let current = index == self.current && !self.busy;
        let text = &self.fields[index];
        let shown = if index == PASSWORD {
            "•".repeat(text.chars().count())
        } else {
            text.clone()
        };
        div()
            .id(("field", index))
            .debug_selector(|| format!("field-{index}"))
            .flex()
            .flex_col()
            .gap_1()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.current = index;
                cx.notify();
            }))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x9ca3af))
                    .child(LABELS[index]),
            )
            .child(
                div()
                    .h(px(36.))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .bg(rgb(0x111827))
                    .border_1()
                    .border_color(if current {
                        rgb(0x60a5fa)
                    } else {
                        rgb(0x374151)
                    })
                    .child(shown)
                    // Where the next character goes.
                    .when(current, |field| {
                        field.child(div().w(px(1.)).h(px(18.)).bg(rgb(0xf9fafb)))
                    }),
            )
    }
}

impl Render for SignInForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields: Vec<_> = (0..self.fields.len())
            .map(|index| self.field(index, cx))
            .collect();
        let (note, wrong) = match (&self.problem, self.busy) {
            (Some(problem), _) => (problem.clone(), true),
            (None, true) => ("signing in".to_owned(), false),
            (None, false) => (String::new(), false),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x0b0f19))
            .text_color(rgb(0xf9fafb))
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &NextField, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousField, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Submit, _, cx| this.submit(cx)))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.insert(&text, cx);
                }
            }))
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(
                div()
                    .w(px(360.))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_xl().child("Sign in to a Jellyfin server"))
                    .children(fields)
                    .child(
                        div()
                            .id("submit")
                            .debug_selector(|| "submit".to_owned())
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_md()
                            .bg(if self.busy {
                                rgb(0x374151)
                            } else {
                                rgb(0x2563eb)
                            })
                            .cursor_pointer()
                            .child("Sign in")
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                    )
                    .child(
                        div()
                            .h(px(40.))
                            .text_sm()
                            .text_color(if wrong { rgb(0xfca5a5) } else { rgb(0x9ca3af) })
                            .child(note),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext};
    use std::{cell::RefCell, rc::Rc};

    type Sent = Rc<RefCell<Vec<(String, String, String)>>>;

    /// A window with the form in it, and what it sends off.
    fn form<'a>(
        address: &str,
        user: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<SignInForm>, Sent, &'a mut VisualTestContext) {
        let (address, user) = (address.to_owned(), user.to_owned());
        let (view, cx) = cx.add_window_view(|window, cx| {
            bind_keys(cx);
            let form = SignInForm::new(&address, &user, cx);
            window.focus(&form.focus, cx);
            form
        });
        let sent = Sent::default();
        let heard = sent.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, filled: &Filled, _| {
                heard.borrow_mut().push((
                    filled.address.clone(),
                    filled.user.clone(),
                    filled.password.clone(),
                ));
            })
            .detach();
        });
        (view, sent, cx)
    }

    fn fields(view: &Entity<SignInForm>, cx: &mut VisualTestContext) -> [String; 3] {
        view.read_with(cx, |form, _| form.fields.clone())
    }

    #[gpui::test]
    fn typing_goes_to_the_field_in_turn_and_enter_sends_it_off(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("", "", cx);

        cx.simulate_keystrokes("h t t p : / / a . b tab a n a tab shift-s 3 c r e t");
        assert_eq!(fields(&view, cx), ["http://a.b", "ana", "S3cret"]);
        // A slip, taken back; and back to the first field the other way round.
        cx.simulate_keystrokes("x backspace shift-tab shift-tab : 8 0");
        assert_eq!(fields(&view, cx), ["http://a.b:80", "ana", "S3cret"]);
        assert!(sent.borrow().is_empty());

        cx.simulate_keystrokes("enter");
        let wanted = (
            "http://a.b:80".to_owned(),
            "ana".to_owned(),
            "S3cret".to_owned(),
        );
        assert_eq!(*sent.borrow(), [wanted]);
        // The password is not kept, and nothing more is taken until the answer.
        assert_eq!(fields(&view, cx)[PASSWORD], "");
        cx.simulate_keystrokes("z enter");
        assert_eq!(fields(&view, cx), ["http://a.b:80", "ana", ""]);
        assert_eq!(sent.borrow().len(), 1);

        // Refused: the form is the user's again, to try another password.
        view.update(cx, |form, cx| form.refused("no".to_owned(), cx));
        cx.simulate_keystrokes("o k enter");
        assert_eq!(sent.borrow().len(), 2);
        assert_eq!(sent.borrow()[1].2, "ok");
    }

    #[gpui::test]
    fn what_is_known_is_filled_in_and_what_is_missing_is_asked_for(cx: &mut TestAppContext) {
        // Address and name known: typing goes to the password.
        let (view, sent, cx) = form("http://a.b", "ana", cx);
        cx.simulate_keystrokes("p w");
        assert_eq!(fields(&view, cx), ["http://a.b", "ana", "pw"]);

        // Nothing is sent without a name, and the name is where typing goes next.
        cx.simulate_keystrokes("shift-tab backspace backspace backspace enter");
        assert!(sent.borrow().is_empty());
        assert!(view.read_with(cx, |form, _| {
            form.summary().contains("User name is missing")
        }));
        cx.simulate_keystrokes("b o enter");
        assert_eq!(sent.borrow()[0].1, "bo");
    }

    #[gpui::test]
    fn pasting_and_clicking_work_too(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("", "", cx);
        // What is pasted may come with a line break.
        cx.write_to_clipboard(ClipboardItem::new_string("http://a.b\n".to_owned()));
        cx.simulate_keystrokes(PASTE_KEY);
        assert_eq!(fields(&view, cx)[ADDRESS], "http://a.b");

        let name = cx.debug_bounds("field-1").unwrap().center();
        cx.simulate_click(name, Modifiers::none());
        cx.simulate_keystrokes("a n a");
        let button = cx.debug_bounds("submit").unwrap().center();
        cx.simulate_click(button, Modifiers::none());
        assert_eq!(sent.borrow().len(), 1);
        assert_eq!(sent.borrow()[0].1, "ana");
        // No password is a password too.
        assert_eq!(sent.borrow()[0].2, "");
    }
}
