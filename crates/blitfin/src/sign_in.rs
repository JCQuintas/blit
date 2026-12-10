//! The form for signing in to a server: its address, a name, a password.
//!
//! GPUI has no text field to take, so there is a small one here: it takes what is typed and
//! pasted at its end and gives up its last character to backspace. No cursor to move, no
//! selection, and no composing of characters out of several keys.

use crate::{
    keyboard::{Keyboard, Typed},
    nearby,
};
use app::pad;
use futures::StreamExt as _;
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, KeyBinding, KeyDownEvent, Stateful, Task, Window,
    actions, div, prelude::*, px, rgb,
};
use jellyfin::NearbyServer;
use std::{net::SocketAddr, time::Duration};

actions!(
    sign_in,
    [
        NextField,
        PreviousField,
        Submit,
        Paste,
        Keys,
        Code,
        Cancel,
        Nearby
    ]
);

/// How long servers on the network have to answer.
const PATIENCE: Duration = Duration::from_secs(2);

/// The platform's key for pasting.
const PASTE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};

/// The key context of the form.
const CONTEXT: &str = "SignIn";
/// And while the board of keys is on screen: no bindings, every key is for the board or is
/// typed (`keyboard`).
const TYPING: &str = "SignInTyping";
/// And while a code is on screen that somebody is to type elsewhere: the one thing to do
/// here is to give it up.
const WAITING: &str = "SignInCode";

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("tab", NextField, context),
        KeyBinding::new("shift-tab", PreviousField, context),
        KeyBinding::new("enter", Submit, context),
        KeyBinding::new(PASTE_KEY, Paste, context),
        // No field has anything to move through, so the arrows go from field to field; they
        // are a controller's ways to move. Its buttons (`app::pad`): one brings the board of
        // keys to type with, one sends the form off.
        KeyBinding::new("up", PreviousField, context),
        KeyBinding::new("down", NextField, context),
        KeyBinding::new("padaccept", Keys, context),
        KeyBinding::new("padstart", Submit, context),
        // Without a name and a password: with a code that somebody signed in lets in.
        KeyBinding::new("shift-enter", Code, context),
        KeyBinding::new("padnorth", Code, context),
        // The next of the servers found on the network, into the address.
        KeyBinding::new("alt-down", Nearby, context),
        KeyBinding::new("padwest", Nearby, context),
    ]);
    let waiting = Some(WAITING);
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, waiting),
        KeyBinding::new("padback", Cancel, waiting),
    ]);
}

/// What a controller's buttons do in the form, for the line that says so.
const PAD_LEGEND: [(pad::Button, &str); 4] = [
    // Both ways, said as one.
    (pad::Button::Up, "↓ field"),
    (pad::Button::Accept, "type"),
    (pad::Button::Start, "sign in"),
    (pad::Button::North, "with a code"),
];
/// And while a code is on screen.
const PAD_WAITING: [(pad::Button, &str); 1] = [(pad::Button::Back, "give up")];
/// And once a server was found on the network.
const PAD_NEARBY: (pad::Button, &str) = (pad::Button::West, "server found");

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

/// The user would rather be let in with a code than type a name and a password: the server
/// at `address` is to be asked for one.
pub(crate) struct ByCode {
    pub address: String,
}

impl EventEmitter<ByCode> for SignInForm {}

/// The user gave up waiting for the code to be let in.
pub(crate) struct Cancelled;

impl EventEmitter<Cancelled> for SignInForm {}

pub(crate) struct SignInForm {
    fields: [String; 3],
    /// Which field takes what is typed.
    current: usize,
    /// What went wrong the last time, or what is missing.
    problem: Option<String>,
    /// Sent off and not answered yet: nothing is taken meanwhile.
    busy: bool,
    /// The code the server gave, to be typed on a device that is signed in. The form waits
    /// while it is there.
    code: Option<String>,
    /// The board of keys, while somebody types with a controller.
    keyboard: Option<Keyboard>,
    /// The servers that answered on the network, in the order they did.
    nearby: Vec<NearbyServer>,
    /// Listens for them while they have time to answer.
    _looking: Option<Task<()>>,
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
            code: None,
            keyboard: None,
            nearby: Vec::new(),
            _looking: None,
            focus: cx.focus_handle(),
        }
    }

    /// Asks `whom` on the network for servers, and offers those that answer.
    pub(crate) fn look_nearby(&mut self, whom: SocketAddr, cx: &mut Context<Self>) {
        let (heard, mut answers) = futures::channel::mpsc::unbounded();
        let asking = cx.background_executor().spawn(async move {
            let asked = nearby::ask(whom, PATIENCE, |server| {
                heard.unbounded_send(server).ok();
            });
            if let Err(error) = asked {
                log::info!("the network was not asked for servers: {error}");
            }
        });
        self._looking = Some(cx.spawn(async move |this, cx| {
            // Kept for as long as its answers are listened to.
            let _asking = asking;
            while let Some(server) = answers.next().await {
                let offered = this.update(cx, |form, cx| form.found(server, cx));
                if offered.is_err() {
                    break;
                }
            }
        }));
    }

    /// A server answered: it is offered, once. Nothing is filled in for it: which server a
    /// name and a password go to is for the user to say.
    pub(crate) fn found(&mut self, server: NearbyServer, cx: &mut Context<Self>) {
        let known = self
            .nearby
            .iter()
            .any(|known| known.address == server.address);
        if !known && self.nearby.len() < nearby::MOST {
            self.nearby.push(server);
            cx.notify();
        }
    }

    /// Puts a server that was found into the address: the one asked for, or the one after
    /// the one that is there, and round.
    fn use_nearby(&mut self, which: Option<usize>, cx: &mut Context<Self>) {
        if self.busy || self.nearby.is_empty() {
            return;
        }
        let which = which.unwrap_or_else(|| {
            let address = self.fields[ADDRESS].trim();
            let there = self
                .nearby
                .iter()
                .position(|server| server.address == address);
            there.map_or(0, |there| (there + 1) % self.nearby.len())
        });
        let Some(server) = self.nearby.get(which) else {
            return;
        };
        self.fields[ADDRESS] = server.address.clone();
        self.problem = None;
        // What is missing next is who signs in.
        if self.current == ADDRESS {
            self.current = USER;
        }
        cx.notify();
    }

    /// What to give the keyboard to for the form to have it.
    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The server said no, or could not be reached: the form is the user's again.
    pub(crate) fn refused(&mut self, problem: String, cx: &mut Context<Self>) {
        (self.busy, self.problem, self.code) = (false, Some(problem), None);
        // The password went with the attempt; it is what has to be typed again.
        self.current = PASSWORD;
        cx.notify();
    }

    /// For a scripted run: what the form shows, without the password.
    pub(crate) fn summary(&self) -> String {
        format!(
            "address={:?} user={:?} password={} busy={} problem={:?}{}{}",
            self.fields[ADDRESS],
            self.fields[USER],
            if self.fields[PASSWORD].is_empty() {
                "empty"
            } else {
                "given"
            },
            self.busy,
            self.problem,
            if self.keyboard.is_some() {
                format!(" keyboard=open field={}", self.current)
            } else if self.code.is_some() {
                " code=shown".to_owned()
            } else {
                String::new()
            },
            if self.nearby.is_empty() {
                String::new()
            } else {
                format!(" nearby={}", self.nearby.len())
            }
        )
    }

    /// Asks to be let in with a code. The address is all that takes.
    fn by_code(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.fields[ADDRESS].trim().is_empty() {
            self.current = ADDRESS;
            self.problem = Some(format!("{} is missing", LABELS[ADDRESS]));
            return cx.notify();
        }
        (self.busy, self.problem, self.keyboard) = (true, None, None);
        cx.emit(ByCode {
            address: self.fields[ADDRESS].trim().to_owned(),
        });
        cx.notify();
    }

    /// The server gave a code: it is shown until it has been let in, or is given up.
    pub(crate) fn show_code(&mut self, code: String, cx: &mut Context<Self>) {
        self.code = Some(code);
        cx.notify();
    }

    /// Gives the code up: the form is the user's again.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.code.take().is_some() {
            self.busy = false;
            cx.emit(Cancelled);
            cx.notify();
        }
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
        // The board on screen is asked first: the keys that are a controller's are its own.
        let typed = self.keyboard.as_mut().and_then(|board| board.key(&key.key));
        match typed {
            Some(Typed::Text(character)) => self.insert(&character.to_string(), cx),
            Some(Typed::Erase) => self.erase(),
            Some(Typed::Done) => self.keyboard = None,
            Some(Typed::NextField) => self.step(true, cx),
            Some(Typed::PreviousField) => self.step(false, cx),
            Some(Typed::Nothing) => {}
            None if key.key == "backspace" => self.erase(),
            None => {
                if let Some(typed) = &key.key_char {
                    self.insert(&typed.clone(), cx);
                }
            }
        }
        cx.notify();
    }

    fn erase(&mut self) {
        if !self.busy {
            self.fields[self.current].pop();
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
        (self.busy, self.problem, self.keyboard) = (true, None, None);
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
            // The code says what is waited for.
            (None, true) if self.code.is_none() => ("signing in".to_owned(), false),
            (None, _) => (String::new(), false),
        };
        let typing = self.keyboard.is_some();
        let kind = cx
            .try_global::<pad::InUse>()
            .map_or(pad::Kind::default(), |in_use| in_use.0);
        let submit = div()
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
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)));
        let quiet = rgb(0x9ca3af);
        let with_code = div()
            .id("with-code")
            .debug_selector(|| "with-code".to_owned())
            .text_sm()
            .text_color(rgb(0x60a5fa))
            .cursor_pointer()
            .child("Or with a code from a device that is signed in (Quick Connect)")
            .on_click(cx.listener(|this, _, _, cx| this.by_code(cx)));
        // A code on screen takes the place of the fields: there is nothing to fill in.
        let waiting = self.code.clone().map(|code| {
            [
                div().text_xl().child("Sign in with a code"),
                div().text_sm().text_color(quiet).child(
                    "On a device that is signed in to this server, open Quick Connect and enter",
                ),
                div()
                    .debug_selector(|| "code".to_owned())
                    .text_3xl()
                    .child(code),
                div()
                    .text_sm()
                    .text_color(quiet)
                    .child("Waiting to be let in. Escape gives it up."),
            ]
        });
        let coded = waiting.is_some();
        let mut says = if coded {
            PAD_WAITING.to_vec()
        } else {
            PAD_LEGEND.to_vec()
        };
        if !coded && !self.nearby.is_empty() {
            says.push(PAD_NEARBY);
        }
        // The servers that answered, each to be clicked into the address. The one that is
        // there is lit.
        let found = (!self.nearby.is_empty() && !typing && !coded).then(|| {
            let address = self.fields[ADDRESS].trim().to_owned();
            let servers = self.nearby.iter().enumerate().map(|(index, server)| {
                div()
                    .id(("nearby", index))
                    .debug_selector(move || format!("nearby-{index}"))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(if server.address == address {
                        rgb(0x60a5fa)
                    } else {
                        rgb(0x374151)
                    })
                    .cursor_pointer()
                    .child(server.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.use_nearby(Some(index), cx);
                    }))
            });
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_sm()
                .child(div().text_color(quiet).child("Found on this network:"))
                .children(servers)
        });
        let form = div()
            .w(px(360.))
            .flex()
            .flex_col()
            .gap_4()
            // The board takes the room of the heading and the button while it is there.
            .when(!typing && !coded, |form| {
                form.child(div().text_xl().child("Sign in to a Jellyfin server"))
            })
            .children(found)
            .when(!coded, |form| form.children(fields))
            .when(!typing && !coded, |form| {
                form.child(submit).child(with_code)
            })
            .children(waiting.into_iter().flatten())
            // What a controller's buttons do here, once one has been used.
            .children(pad::legend(&says, cx).filter(|_| !typing).map(|legend| {
                div()
                    .text_xs()
                    .text_color(rgb(0x9ca3af))
                    .debug_selector(|| "pad-legend".to_owned())
                    .child(legend)
            }))
            .child(
                div()
                    .h(px(40.))
                    .text_sm()
                    .text_color(if wrong { rgb(0xfca5a5) } else { rgb(0x9ca3af) })
                    .child(note),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x0b0f19))
            .text_color(rgb(0xf9fafb))
            .track_focus(&self.focus)
            .key_context(if coded {
                WAITING
            } else if typing {
                TYPING
            } else {
                CONTEXT
            })
            .on_action(cx.listener(|this, _: &Code, _, cx| this.by_code(cx)))
            .on_action(cx.listener(|this, _: &Nearby, _, cx| this.use_nearby(None, cx)))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.cancel(cx)))
            .on_action(cx.listener(|this, _: &NextField, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousField, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Submit, _, cx| this.submit(cx)))
            .on_action(cx.listener(|this, _: &Keys, _, cx| {
                if !this.busy {
                    this.keyboard = Some(Keyboard::default());
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.insert(&text, cx);
                }
            }))
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(form),
            )
            .children(self.keyboard.map(|keyboard| keyboard.render(kind, true)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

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
    fn a_controller_fills_the_form_in_with_the_board_of_keys(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("", "", cx);
        let board = |cx: &mut VisualTestContext| cx.debug_bounds("keyboard").is_some();
        assert!(!board(cx));

        // Accept brings the board; on it accept types what it is on, which is "q" at first.
        cx.simulate_keystrokes("padaccept padaccept right padaccept");
        assert!(board(cx));
        assert_eq!(fields(&view, cx), ["qw", "", ""]);
        // West takes a letter back, the left bumper is shift for one, north is a space that
        // the form takes off the ends.
        cx.simulate_keystrokes("padwest padlb padaccept padnorth");
        assert_eq!(fields(&view, cx), ["qW ", "", ""]);
        // The right trigger goes on to the next field with the board still there; the left
        // one back.
        cx.simulate_keystrokes("padrt padaccept padrt padrb padaccept padlt padaccept");
        assert_eq!(fields(&view, cx), ["qW ", "w_", "_"]);
        // A real keyboard types meanwhile.
        cx.simulate_input("x");
        assert_eq!(fields(&view, cx)[1], "w_x");

        // Start puts the board away, and then sends the form off.
        cx.simulate_keystrokes("padstart");
        assert!(!board(cx) && sent.borrow().is_empty());
        cx.simulate_keystrokes("padstart");
        assert_eq!(
            *sent.borrow(),
            [("qW".to_owned(), "w_x".to_owned(), "_".to_owned())]
        );
    }

    #[gpui::test]
    fn a_code_takes_the_address_alone_and_can_be_given_up(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("", "", cx);
        let asked: Rc<RefCell<Vec<String>>> = Rc::default();
        let given_up = Rc::new(Cell::new(0));
        let (heard, counted) = (asked.clone(), given_up.clone());
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, asked: &ByCode, _| {
                heard.borrow_mut().push(asked.address.clone());
            })
            .detach();
            cx.subscribe(&view, move |_, _: &Cancelled, _| {
                counted.set(counted.get() + 1);
            })
            .detach();
        });
        let says = |what: &str, cx: &mut VisualTestContext| {
            view.read_with(cx, |form, _| form.summary().contains(what))
        };

        // Without an address there is nobody to ask for a code.
        cx.simulate_keystrokes("shift-enter");
        assert!(asked.borrow().is_empty());
        assert!(says("Server address is missing", cx));
        // With one, a controller's button asks, and no name or password is wanted.
        cx.simulate_keystrokes("h t t p : / / a . b padnorth");
        assert_eq!(*asked.borrow(), ["http://a.b"]);
        assert!(cx.debug_bounds("code").is_none());

        // The code takes the fields' place, and nothing is typed or sent off meanwhile.
        view.update(cx, |form, cx| form.show_code("123456".to_owned(), cx));
        assert!(cx.debug_bounds("code").is_some() && cx.debug_bounds("field-0").is_none());
        assert!(says("code=shown", cx));
        cx.simulate_keystrokes("x enter shift-enter");
        assert!(sent.borrow().is_empty());
        assert_eq!(asked.borrow().len(), 1);
        // Back gives it up: the form again, as it was.
        cx.simulate_keystrokes("padback");
        assert_eq!(given_up.get(), 1);
        assert!(cx.debug_bounds("code").is_none() && cx.debug_bounds("field-0").is_some());
        assert_eq!(fields(&view, cx), ["http://a.b", "", ""]);

        // A click on the line under the button asks as well. A server that gives no codes:
        // the form says so and is the user's again.
        let at = cx.debug_bounds("with-code").unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(asked.borrow().len(), 2);
        view.update(cx, |form, cx| form.refused("no codes here".to_owned(), cx));
        assert!(says("no codes here", cx) && !says("code=shown", cx));
        cx.simulate_keystrokes("escape");
        assert_eq!(given_up.get(), 1);
    }

    #[gpui::test]
    fn servers_found_on_the_network_are_offered_and_picked(cx: &mut TestAppContext) {
        let (view, _, cx) = form("", "", cx);
        let server = |name: &str, address: &str| NearbyServer {
            id: name.to_owned(),
            address: address.to_owned(),
            name: name.to_owned(),
        };
        // Nothing found: nothing offered, and nothing to take.
        cx.simulate_keystrokes("padwest alt-down");
        assert!(cx.debug_bounds("nearby-0").is_none());
        assert_eq!(fields(&view, cx)[0], "");

        view.update(cx, |form, cx| {
            form.found(server("Living room", "http://10.0.0.2:8096"), cx);
            form.found(server("Attic", "http://10.0.0.3:8096"), cx);
            // Heard again: offered once.
            form.found(server("Living room", "http://10.0.0.2:8096"), cx);
        });
        assert!(cx.debug_bounds("nearby-1").is_some() && cx.debug_bounds("nearby-2").is_none());
        // Nothing is filled in for having been found.
        assert_eq!(fields(&view, cx)[0], "");

        // West on a controller takes the first, and what is typed next is the name.
        cx.simulate_keystrokes("padwest a");
        assert_eq!(fields(&view, cx), ["http://10.0.0.2:8096", "a", ""]);
        // Again, by either: the next, and round.
        cx.simulate_keystrokes("alt-down");
        assert_eq!(fields(&view, cx)[0], "http://10.0.0.3:8096");
        cx.simulate_keystrokes("padwest");
        assert_eq!(fields(&view, cx)[0], "http://10.0.0.2:8096");
        // A click takes the one clicked.
        let at = cx.debug_bounds("nearby-1").unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(fields(&view, cx), ["http://10.0.0.3:8096", "a", ""]);
        assert!(view.read_with(cx, |form, _| form.summary().contains("nearby=2")));

        // No more are offered than there is room for.
        view.update(cx, |form, cx| {
            for more in 0..9 {
                form.found(server(&format!("s{more}"), &format!("http://s{more}")), cx);
            }
        });
        assert!(cx.debug_bounds("nearby-3").is_some() && cx.debug_bounds("nearby-4").is_none());
    }

    #[gpui::test]
    fn the_ways_to_move_go_from_field_to_field(cx: &mut TestAppContext) {
        let (view, _, cx) = form("", "", cx);
        let current = |cx: &mut VisualTestContext| view.read_with(cx, |form, _| form.current);
        cx.simulate_keystrokes("down down");
        assert_eq!(current(cx), PASSWORD);
        cx.simulate_keystrokes("down up");
        assert_eq!(current(cx), PASSWORD);
        cx.simulate_keystrokes("up");
        assert_eq!(current(cx), USER);
        // Once a controller has been used, a line says what its buttons do here.
        assert!(cx.debug_bounds("pad-legend").is_none());
        cx.update(|_, cx| cx.set_global(pad::InUse(pad::Kind::Nintendo)));
        view.update(cx, |_, cx| cx.notify());
        assert!(cx.debug_bounds("pad-legend").is_some());
        // Back closes the board too, and what was typed stays.
        cx.simulate_keystrokes("padaccept padaccept padback");
        assert!(cx.debug_bounds("keyboard").is_none());
        assert_eq!(fields(&view, cx), ["", "q", ""]);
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
