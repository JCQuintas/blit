//! The form for signing in to a server: its address, a name, a password. Above the fields it
//! offers who signed in from here before, to go back to, and the servers that answer on the
//! network.
//!
//! The fields are `app::field`'s (docs/decisions/0064): the one the keys are on has them
//! itself, with its caret and its selection, unless something else here does: the row of
//! what is offered, the board of keys, a code that is waited for.

use crate::{
    keyboard::{Keyboard, Typed},
    nearby,
    server::Kept,
};
use app::field::{Changed, TextField};
use app::theme;
use app::{legend, pad, size, size::sized};
use futures::StreamExt as _;
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, KeyBinding, KeyDownEvent, MouseButton,
    Stateful, Task, Window, actions, div, prelude::*, rgb,
};
use jellyfin::NearbyServer;
use std::{net::SocketAddr, time::Duration};

actions!(
    sign_in,
    [
        NextField,
        PreviousField,
        Left,
        Right,
        Submit,
        Paste,
        Keys,
        Code,
        Cancel,
        Smaller,
        Bigger,
        Reveal
    ]
);

/// How long servers on the network have to answer.
const PATIENCE: Duration = Duration::from_secs(2);
/// How many of those who signed in before are offered: what fits above the fields.
const MOST_KEPT: usize = 4;

/// The platform's key for pasting.
const PASTE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};

/// The keys for drawing everything smaller and bigger, as they are bound and as they are
/// said: where a television is met first, before there is a list to pick the size from.
const SIZE_KEYS: [(&str, &str); 2] = if cfg!(target_os = "macos") {
    [("cmd--", "cmd -"), ("cmd-=", "cmd +")]
} else {
    [("ctrl--", "ctrl -"), ("ctrl-=", "ctrl +")]
};

/// The key that shows the password as it is typed, and hides it again: as it is bound, and
/// as it is said.
const REVEAL_KEY: (&str, &str) = if cfg!(target_os = "macos") {
    ("cmd-e", "cmd E")
} else {
    ("ctrl-e", "ctrl E")
};

/// The key context of the form.
const CONTEXT: &str = "SignIn";
/// And while the board of keys is on screen: no bindings, every key is for the board or is
/// typed (`keyboard`).
const TYPING: &str = "SignInTyping";
/// And while a code is on screen that somebody is to type elsewhere: the one thing to do
/// here is to give it up.
const WAITING: &str = "SignInCode";

/// Everything one step smaller, or one bigger.
fn resize(up: bool, cx: &mut App) {
    size::pick_screen(size::beside(size::picked(cx).screen(), up), cx);
}

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("tab", NextField, context),
        KeyBinding::new("shift-tab", PreviousField, context),
        KeyBinding::new("enter", Submit, context),
        // Up and down go from field to field; left and right along the row of what is
        // offered above them, and in a field they are the field's own, through its text.
        // They are a controller's ways to move. Its buttons (`app::pad`): one brings the
        // board of keys to type with, or takes what is offered; one sends the form off.
        KeyBinding::new("up", PreviousField, context),
        KeyBinding::new("down", NextField, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("padaccept", Keys, context),
        KeyBinding::new("padstart", Submit, context),
        // Without a name and a password: with a code that somebody signed in lets in.
        KeyBinding::new("shift-enter", Code, context),
        KeyBinding::new("padnorth", Code, context),
        // How big everything is drawn (docs/decisions/0058).
        KeyBinding::new(SIZE_KEYS[0].0, Smaller, context),
        KeyBinding::new(SIZE_KEYS[1].0, Bigger, context),
        KeyBinding::new("padlb", Smaller, context),
        KeyBinding::new("padrb", Bigger, context),
        KeyBinding::new(REVEAL_KEY.0, Reveal, context),
        KeyBinding::new("padselect", Reveal, context),
    ]);
    // For while the keys are not in a field, which pastes by itself. A browser hands over
    // what is pasted only where nothing takes the key.
    if cfg!(not(target_arch = "wasm32")) {
        cx.bind_keys([KeyBinding::new(PASTE_KEY, Paste, context)]);
    }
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
/// And while they are on what is offered above the fields.
const PAD_OFFERED: [(pad::Button, &str); 3] = [
    (pad::Button::Up, "↓ field"),
    (pad::Button::Accept, "pick"),
    (pad::Button::North, "with a code"),
];
/// And while a code is on screen.
const PAD_WAITING: [(pad::Button, &str); 1] = [(pad::Button::Back, "give up")];

/// The fields, in the order they are shown and gone through.
const ADDRESS: usize = 0;
const USER: usize = 1;
const PASSWORD: usize = 2;
const LABELS: [&str; 3] = ["Server address", "User name", "Password"];

/// What an empty address field shows: how one is written.
const ADDRESS_LIKE: &str = "http://192.168.1.10:8096";

/// What went wrong, for whoever is signing in: which field it is about, if one, and in
/// place of the line a log has of it, what happened and what to try. `problem` is what the
/// rest of the program said, `address` what was tried.
fn plainly(problem: &str, address: &str) -> (Option<usize>, String) {
    let about = |words: &str| problem.contains(words);
    let missing =
        (0..LABELS.len()).find(|field| problem == format!("{} is missing", LABELS[*field]));
    if missing.is_some() {
        (missing, problem.to_owned())
    } else if about("could not reach the server") {
        let said = format!(
            "No server answered at {address}. Check the address and its port, and that the \
             server is running."
        );
        (Some(ADDRESS), said)
    } else if about("server address") {
        let said = format!("An address starts with http:// or https://, as in {ADDRESS_LIKE}.");
        (Some(ADDRESS), said)
    } else if about("rejected the credentials") {
        let said = "The server did not take this name and password. Check the name, and type \
                    the password again.";
        (Some(PASSWORD), said.to_owned())
    } else if about("could not read the server's answer")
        || about("answered with HTTP")
        || about("not found on the server")
    {
        let said = format!("What answers at {address} is not a Jellyfin server this can talk to.");
        (Some(ADDRESS), said)
    } else {
        (None, problem.to_owned())
    }
}

/// An address as it was typed, with what it most likely begins with where nothing was
/// typed before the name: `https://` for a name on the internet, and for the ports that
/// speak it, `http://` for a number, a name of the house and any other port, which is
/// what a Jellyfin server at home answers to. Seven characters less on a board of keys.
fn with_scheme(typed: &str) -> String {
    let typed = typed.trim();
    if typed.is_empty() || typed.contains("://") {
        return typed.to_owned();
    }
    let host = typed.split('/').next().unwrap_or(typed);
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let (host, port) = match host.rsplit_once(':') {
        Some((host, port)) if digits(port) => (host, Some(port)),
        _ => (host, None),
    };
    // A name with a dot in it that is no number: somewhere on the internet.
    let named = host.contains('.')
        && !host.split('.').all(digits)
        && !host.ends_with(".local")
        && !host.ends_with(".lan");
    let secure = match port {
        Some(port) => matches!(port, "443" | "8920"),
        None => named,
    };
    format!("{}://{typed}", if secure { "https" } else { "http" })
}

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
    fields: [Entity<TextField>; 3],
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
    /// Who signed in from here before and was not signed out: offered, to go back to.
    kept: Vec<Kept>,
    /// The servers that answered on the network, in the order they did: offered after those.
    nearby: Vec<NearbyServer>,
    /// Which of what is offered the keys are on, counted through both; `None` while they
    /// are on a field.
    picking: Option<usize>,
    /// Listens for servers while they have time to answer.
    _looking: Option<Task<()>>,
    focus: FocusHandle,
}

impl SignInForm {
    /// A form with the address and the name filled in as far as they are known.
    pub(crate) fn new(address: &str, user: &str, cx: &mut Context<Self>) -> Self {
        let field = |text: &str, make: fn(TextField) -> TextField, cx: &mut Context<Self>| {
            let field = cx.new(|cx| {
                let mut field = make(TextField::new(cx));
                field.set_text(text, cx);
                field
            });
            // What is typed is for a field, wherever the keys were, and takes back what
            // was said to be wrong.
            cx.subscribe(&field, |this, _, _: &Changed, cx| {
                (this.problem, this.picking) = (None, None);
                cx.notify();
            })
            .detach();
            field
        };
        let fields = [
            field(address, |field| field.like(ADDRESS_LIKE), cx),
            field(user, |field| field, cx),
            field("", TextField::secret, cx),
        ];
        // Start where something is missing.
        let known = [address, user];
        let current = known.iter().position(|text| text.is_empty());
        let current = current.unwrap_or(PASSWORD);
        Self {
            fields,
            current,
            problem: None,
            busy: false,
            code: None,
            keyboard: None,
            kept: Vec::new(),
            nearby: Vec::new(),
            picking: None,
            _looking: None,
            focus: cx.focus_handle(),
        }
    }

    /// What the field at `index` has in it.
    fn text(&self, index: usize, cx: &App) -> String {
        self.fields[index].read(cx).text().to_owned()
    }

    /// Puts `text` into the field at `index`, in place of what it has.
    fn fill(&self, index: usize, text: &str, cx: &mut Context<Self>) {
        self.fields[index].update(cx, |field, cx| field.set_text(text, cx));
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
            self.offered(cx);
        }
    }

    /// Offers who signed in from here before. Whoever is in the fields already comes last:
    /// it is the others that are asked for.
    pub(crate) fn offer(&mut self, mut kept: Vec<Kept>, cx: &mut Context<Self>) {
        let (address, user) = (self.text(ADDRESS, cx), self.text(USER, cx));
        kept.sort_by_key(|kept| kept.address == address && kept.user == user);
        kept.truncate(MOST_KEPT);
        (self.kept, self.picking) = (kept, None);
        self.offered(cx);
    }

    /// How many are offered.
    fn offers(&self) -> usize {
        self.kept.len() + self.nearby.len()
    }

    /// Something is offered that was not. The keys go there if nothing was typed where they
    /// are and nothing is said to be wrong: who is back, or is at a server that was found,
    /// has one press to make. What is typed goes to the field all the same.
    fn offered(&mut self, cx: &mut Context<Self>) {
        let untouched = self.text(self.current, cx).is_empty()
            && self.text(PASSWORD, cx).is_empty()
            && self.problem.is_none()
            && self.keyboard.is_none()
            && !self.busy;
        if self.picking.is_none() && self.offers() > 0 && untouched {
            self.picking = Some(0);
        }
        cx.notify();
    }

    /// The address of what is offered at `index`.
    fn offer_address(&self, index: usize) -> Option<&str> {
        match self.kept.get(index) {
            Some(kept) => Some(&kept.address),
            // Past those who were here: the servers found.
            None => {
                let server = self.nearby.get(index - self.kept.len());
                server.map(|server| server.address.as_str())
            }
        }
    }

    /// Takes what is offered at `index`: somebody who was here is signed in as at once, a
    /// server that was found goes into the address.
    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.picking = None;
        if let Some(kept) = self.kept.get(index) {
            // No password: the sign-in that was kept is tried before one is needed.
            self.fill(ADDRESS, &kept.address, cx);
            self.fill(USER, &kept.user, cx);
            self.fill(PASSWORD, "", cx);
            return self.submit(cx);
        }
        if let Some(address) = self.offer_address(index).map(str::to_owned) {
            self.fill(ADDRESS, &address, cx);
            self.problem = None;
            // What is missing next is who signs in.
            self.current = USER;
        }
        cx.notify();
    }

    /// Along the row of what is offered, and round.
    fn along(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.offers().max(1);
        if let Some(index) = self.picking {
            self.picking = Some((index + if forward { 1 } else { count - 1 }) % count);
            cx.notify();
        }
    }

    /// What to give the keyboard to for the form to have it.
    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The server said no, or could not be reached: the form is the user's again.
    pub(crate) fn refused(&mut self, problem: String, cx: &mut Context<Self>) {
        // The password went with the attempt and has to be typed again; the keys go to
        // what the refusal is about, which may be the address.
        let about = plainly(&problem, &self.text(ADDRESS, cx)).0;
        (self.busy, self.problem, self.code) = (false, Some(problem), None);
        (self.current, self.picking) = (about.unwrap_or(PASSWORD), None);
        cx.notify();
    }

    /// For a scripted run: what the form shows, without the password.
    pub(crate) fn summary(&self, cx: &App) -> String {
        let offered = if self.offers() == 0 {
            String::new()
        } else {
            let on = self.picking.map(|index| format!(" on={index}"));
            format!(
                " kept={} nearby={}{}",
                self.kept.len(),
                self.nearby.len(),
                on.unwrap_or_default()
            )
        };
        format!(
            "address={:?} user={:?} password={} busy={} problem={:?}{}{offered}",
            self.text(ADDRESS, cx),
            self.text(USER, cx),
            if self.text(PASSWORD, cx).is_empty() {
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
            }
        )
    }

    /// Asks to be let in with a code. The address is all that takes; on something that is
    /// offered, it is that one's.
    fn by_code(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let on = self.picking.take();
        let offered = on.and_then(|index| self.offer_address(index));
        if let Some(address) = offered.map(str::to_owned) {
            self.fill(ADDRESS, &address, cx);
        }
        let address = with_scheme(&self.text(ADDRESS, cx));
        if address.is_empty() {
            self.current = ADDRESS;
            self.problem = Some(format!("{} is missing", LABELS[ADDRESS]));
            return cx.notify();
        }
        self.fill(ADDRESS, &address, cx);
        (self.busy, self.problem, self.keyboard) = (true, None, None);
        cx.emit(ByCode { address });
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

    /// From field to field and round, by way of the row of what is offered if there is one:
    /// it is above the first field.
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.fields.len();
        let row = self.offers() > 0 && self.keyboard.is_none();
        let edge = if forward { count - 1 } else { ADDRESS };
        match self.picking.take() {
            Some(_) => self.current = if forward { ADDRESS } else { count - 1 },
            None if row && self.current == edge => self.picking = Some(0),
            None => self.current = (self.current + if forward { 1 } else { count - 1 }) % count,
        }
        cx.notify();
    }

    /// Types text into the current field, where its caret is: for while the keys are not
    /// the field's own.
    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        // What is typed is for a field, wherever the keys were.
        (self.picking, self.problem) = (None, None);
        self.fields[self.current].update(cx, |field, cx| field.insert(text, cx));
        cx.notify();
    }

    /// Whether the field the keys are on is to have them itself: nothing else here does.
    fn in_field(&self) -> bool {
        let elsewhere = self.picking.is_some() || self.keyboard.is_some() || self.code.is_some();
        !self.busy && !elsewhere
    }

    /// Shows the password as it is, or hides it again.
    fn reveal(&mut self, cx: &mut Context<Self>) {
        self.fields[PASSWORD].update(cx, |field, cx| field.reveal(!field.revealed(), cx));
        cx.notify();
    }

    /// A key that no binding took, while the keys are not a field's own: on the row of what
    /// is offered, or with the board of keys on screen.
    fn key_down(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        // A field that has the keys takes what is typed by itself.
        let field = self.fields[self.current].read(cx).focus_handle();
        if field.is_focused(window) {
            return;
        }
        // Shortcuts are not typing.
        if key.modifiers.platform || key.modifiers.control {
            return;
        }
        // The one button the board has no use for.
        if key.key == "padselect" && self.keyboard.is_some() {
            return self.reveal(cx);
        }
        // The board on screen is asked first: the keys that are a controller's are its own.
        let typed = self.keyboard.as_mut().and_then(|board| board.key(&key.key));
        match typed {
            Some(Typed::Text(character)) => self.insert(&character.to_string(), cx),
            Some(Typed::Erase) => self.erase(cx),
            Some(Typed::Done) => self.keyboard = None,
            Some(Typed::NextField) => self.step(true, cx),
            Some(Typed::PreviousField) => self.step(false, cx),
            Some(Typed::Nothing) => {}
            None if key.key == "backspace" => self.erase(cx),
            None => {
                if let Some(typed) = &key.key_char {
                    self.insert(&typed.clone(), cx);
                }
            }
        }
        cx.notify();
    }

    /// A click on a key of the board.
    fn board_click(&mut self, row: usize, column: usize, cx: &mut Context<Self>) {
        let Some(board) = &mut self.keyboard else {
            return;
        };
        match board.click(row, column) {
            Typed::Text(character) => self.insert(&character.to_string(), cx),
            Typed::Erase => self.erase(cx),
            Typed::Done => self.keyboard = None,
            Typed::Nothing | Typed::NextField | Typed::PreviousField => {}
        }
        cx.notify();
    }

    /// Takes the character before the caret of the current field. From the row of what is
    /// offered it only goes back to the field: nothing there was looked at.
    fn erase(&mut self, cx: &mut Context<Self>) {
        if !self.busy && self.picking.take().is_none() {
            self.fields[self.current].update(cx, |field, cx| field.erase(cx));
        }
    }

    /// Enter, and a controller's button for sending off: on something that is offered they
    /// take it.
    fn accept(&mut self, cx: &mut Context<Self>) {
        match self.picking {
            Some(index) => self.pick(index, cx),
            None => self.submit(cx),
        }
    }

    /// A controller's button for typing: the board of keys, or what is offered there.
    fn keys(&mut self, cx: &mut Context<Self>) {
        match self.picking {
            Some(index) => self.pick(index, cx),
            None if !self.busy => {
                self.keyboard = Some(Keyboard::default());
                cx.notify();
            }
            None => {}
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.picking = None;
        // The password may be empty: some users have none.
        let missing = [ADDRESS, USER]
            .into_iter()
            .find(|field| self.text(*field, cx).trim().is_empty());
        if let Some(missing) = missing {
            self.current = missing;
            self.problem = Some(format!("{} is missing", LABELS[missing]));
            cx.notify();
            return;
        }
        (self.busy, self.problem, self.keyboard) = (true, None, None);
        // The address as it is asked at, for whoever typed less of it to see.
        let address = with_scheme(&self.text(ADDRESS, cx));
        self.fill(ADDRESS, &address, cx);
        // Not kept here once it is on its way, and the next one is not shown unasked.
        let password = self.fields[PASSWORD].update(cx, |field, cx| {
            field.reveal(false, cx);
            field.take(cx)
        });
        cx.emit(Filled {
            address,
            user: self.text(USER, cx).trim().to_owned(),
            password,
        });
        cx.notify();
    }

    fn field(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        // Typing goes to this field, also while something offered is lit; enter does not
        // then, and the ring is the offer's.
        let current = index == self.current && !self.busy;
        let ringed = current && self.picking.is_none();
        // What went wrong is said under the field it is about.
        let address = self.text(ADDRESS, cx);
        let said = self
            .problem
            .as_ref()
            .map(|problem| plainly(problem, &address));
        let wrong = said
            .filter(|(about, _)| *about == Some(index))
            .map(|(_, said)| said);
        // A password can be looked at while it is typed: with a board of keys on a
        // television there is no other way to see a slip.
        let reveal = (index == PASSWORD).then(|| {
            let revealed = self.fields[PASSWORD].read(cx).revealed();
            div()
                .id("reveal")
                .debug_selector(|| "reveal".to_owned())
                .flex_none()
                .h_full()
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(rgb(theme::TEXT_QUIET))
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(theme::TEXT)))
                .child(if revealed { "Hide" } else { "Show" })
                .child(legend::cap(pad::press_name(
                    pad::Button::Select,
                    REVEAL_KEY.1,
                    cx,
                )))
                .on_click(cx.listener(|this, _, _, cx| this.reveal(cx)))
        });
        div()
            .id(("field", index))
            .debug_selector(|| format!("field-{index}"))
            .flex()
            .flex_col()
            .gap_1()
            // As the button goes down, which is when the field itself takes the keys.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    (this.current, this.picking) = (index, None);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(LABELS[index]),
            )
            .child(
                div()
                    .h(sized(36.))
                    .flex()
                    .items_center()
                    .rounded_md()
                    .overflow_hidden()
                    .bg(rgb(theme::SURFACE))
                    .border_1()
                    .border_color(rgb(if ringed {
                        theme::ACCENT
                    } else if wrong.is_some() {
                        theme::WRONG
                    } else {
                        theme::LINE_STRONG
                    }))
                    .child(self.fields[index].clone())
                    .children(reveal),
            )
            .children(wrong.map(|said| {
                div()
                    .debug_selector(|| "wrong".to_owned())
                    .text_sm()
                    .text_color(rgb(theme::WRONG))
                    .child(said)
            }))
    }

    /// One of what is offered, to click, or to be on with the keys and lit.
    fn offer_box(&self, index: usize, label: String, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(("offer", index))
            .debug_selector(move || format!("offer-{index}"))
            .px_2()
            .max_w(sized(340.))
            .truncate()
            .rounded_md()
            .border_1()
            .border_color(if self.picking == Some(index) {
                rgb(theme::ACCENT)
            } else {
                rgb(theme::LINE)
            })
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::RAISED)))
            .active(|style| style.bg(rgb(theme::PRESSED)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)))
    }
}

impl Render for SignInForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The keys are the current field's own, or the form's: whichever, while they are
        // here at all.
        let field = self.fields[self.current].read(cx).focus_handle();
        let wanted = if self.in_field() {
            field
        } else {
            self.focus.clone()
        };
        if self.focus.contains_focused(window, cx) && !wanted.is_focused(window) {
            window.focus(&wanted, cx);
        }
        let (off, current) = (self.busy || self.code.is_some(), self.current);
        for (index, field) in self.fields.iter().enumerate() {
            field.update(cx, |field, cx| {
                field.turn_off(off, cx);
                // Where the next character goes shows while the keys are elsewhere too.
                field.hold_caret(index == current, cx);
            });
        }
        let fields: Vec<_> = (0..self.fields.len())
            .map(|index| self.field(index, cx))
            .collect();
        let address = self.text(ADDRESS, cx);
        let unplaced = self.problem.as_ref().and_then(|problem| {
            let (about, said) = plainly(problem, &address);
            about.is_none().then_some(said)
        });
        // What is about no field is said under the form. The rest is said under its field,
        // and the button says that the form was sent off.
        let wrong = unplaced.is_some();
        let note = unplaced.unwrap_or_default();
        let typing = self.keyboard.is_some();
        let kind = cx
            .try_global::<pad::InUse>()
            .map_or(pad::Kind::default(), |in_use| in_use.0);
        let submit = div()
            .id("submit")
            .debug_selector(|| "submit".to_owned())
            .h(sized(36.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            // Dimmer while enter would take what is offered and lit instead.
            .bg(if self.busy {
                rgb(theme::LINE)
            } else if self.picking.is_some() {
                rgb(theme::ACCENT_DIM)
            } else {
                rgb(theme::ACCENT_FILL)
            })
            // Sent off, it says so and is nothing to press.
            .when(!self.busy, |button| {
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::ACCENT_FILL_OVER)))
                    .active(|style| style.bg(rgb(theme::ACCENT_DIM)))
            })
            .when(self.busy, |button| button.text_color(rgb(theme::TEXT_SOFT)))
            .gap_2()
            .child(if self.busy {
                "Signing in…"
            } else {
                "Sign in"
            })
            // What sends the form off, as "Play" says what plays.
            .children(
                (!self.busy)
                    .then(|| legend::cap_on_fill(pad::press_name(pad::Button::Start, "enter", cx))),
            )
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)));
        let quiet = rgb(theme::TEXT_QUIET);
        let with_code = div()
            .id("with-code")
            .debug_selector(|| "with-code".to_owned())
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .text_color(rgb(theme::ACCENT))
            .cursor_pointer()
            .hover(|style| style.underline())
            .child("Or with a code (Quick Connect)")
            // Its key, which nothing else on the form says.
            .child(legend::cap(pad::press_name(
                pad::Button::North,
                "shift enter",
                cx,
            )))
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
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_sm()
                    .text_color(quiet)
                    .child("Waiting to be let in.")
                    .child(
                        div()
                            .id("give-up")
                            .debug_selector(|| "give-up".to_owned())
                            .h(sized(32.))
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(theme::LINE_STRONG))
                            .text_color(rgb(theme::TEXT))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme::RAISED)))
                            .active(|style| style.bg(rgb(theme::PRESSED)))
                            .child("Give up")
                            .child(legend::cap(pad::press_name(pad::Button::Back, "esc", cx)))
                            .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                    ),
            ]
        });
        let coded = waiting.is_some();
        let says: &[(pad::Button, &str)] = if coded {
            &PAD_WAITING
        } else if self.picking.is_some() {
            &PAD_OFFERED
        } else {
            &PAD_LEGEND
        };
        // What is offered, each to be clicked: who was here before, then the servers that
        // answered. One row to the keys, two lines to the eye.
        let was_here: Vec<_> = (self.kept.iter().enumerate())
            .map(|(index, kept)| {
                let label = format!("{} · {}", kept.user, kept.server);
                self.offer_box(index, label, cx)
            })
            .collect();
        let found: Vec<_> = (self.nearby.iter().enumerate())
            .map(|(index, server)| self.offer_box(self.kept.len() + index, server.name.clone(), cx))
            .collect();
        let offered = |title: &'static str, boxes: Vec<Stateful<Div>>| {
            (!boxes.is_empty() && !typing && !coded).then(|| {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .child(div().text_color(quiet).child(title))
                    .children(boxes)
            })
        };
        // How big everything is drawn, in the corner: a television is met here first, and
        // the list that has this is behind signing in.
        let sizing = (!typing && !coded).then(|| {
            let pick = cx.listener(|_, step: &usize, _, cx| {
                size::pick_screen(*step, cx);
                cx.notify();
            });
            let [smaller, bigger] = SIZE_KEYS.map(|(_, said)| said);
            div()
                .absolute()
                .top_3()
                .right_4()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(quiet)
                .child("Size")
                .child(size::steps("size-steps", size::picked(cx).screen(), pick))
                .child(legend::cap(pad::press_name(
                    pad::Button::LeftBumper,
                    smaller,
                    cx,
                )))
                .child(legend::cap(pad::press_name(
                    pad::Button::RightBumper,
                    bigger,
                    cx,
                )))
        });
        let form = div()
            .w(sized(360.))
            .flex()
            .flex_col()
            .gap_4()
            // The board takes the room of the heading and the button while it is there.
            .when(!typing && !coded, |form| {
                form.child(div().text_xl().child("Sign in to a Jellyfin server"))
            })
            .children(offered("Signed in before:", was_here))
            .children(offered("Found on this network:", found))
            .when(!coded, |form| form.children(fields))
            .when(!typing && !coded, |form| {
                form.child(submit).child(with_code)
            })
            .children(waiting.into_iter().flatten())
            // What a controller's buttons do here, once one has been used.
            // The keys need no line: the form says what it takes.
            .children(
                (cx.has_global::<pad::InUse>() && !typing && !coded)
                    .then(|| legend::line(says, &[], cx).flex_wrap()),
            )
            .child(
                div()
                    .h(sized(40.))
                    .text_sm()
                    .text_color(if wrong {
                        rgb(theme::WRONG)
                    } else {
                        rgb(theme::TEXT_QUIET)
                    })
                    .child(note),
            );
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::TEXT))
            .track_focus(&self.focus)
            .children(sizing)
            .key_context(if coded {
                WAITING
            } else if typing {
                TYPING
            } else {
                CONTEXT
            })
            .on_action(cx.listener(|_, _: &Smaller, _, cx| resize(false, cx)))
            .on_action(cx.listener(|_, _: &Bigger, _, cx| resize(true, cx)))
            .on_action(cx.listener(|this, _: &Code, _, cx| this.by_code(cx)))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.cancel(cx)))
            .on_action(cx.listener(|this, _: &NextField, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousField, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Left, _, cx| this.along(false, cx)))
            .on_action(cx.listener(|this, _: &Right, _, cx| this.along(true, cx)))
            .on_action(cx.listener(|this, _: &Submit, _, cx| this.accept(cx)))
            .on_action(cx.listener(|this, _: &Keys, _, cx| this.keys(cx)))
            .on_action(cx.listener(|this, _: &Reveal, _, cx| this.reveal(cx)))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.insert(&text, cx);
                }
            }))
            .on_key_down(cx.listener(|this, event, window, cx| {
                this.key_down(event, window, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(form),
            )
            .children(self.keyboard.map(|keyboard| {
                keyboard.render(kind, true, |row, column| {
                    Box::new(cx.listener(move |this, _, _, cx| {
                        this.board_click(row, column, cx);
                    }))
                })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_typed_without_its_beginning_gets_the_likely_one() {
        for (typed, asked) in [
            ("192.168.1.10:8096", "http://192.168.1.10:8096"),
            ("192.168.1.10", "http://192.168.1.10"),
            ("nas:8096", "http://nas:8096"),
            ("nas.local", "http://nas.local"),
            ("localhost:8096/jellyfin", "http://localhost:8096/jellyfin"),
            ("[::1]:8096", "http://[::1]:8096"),
            ("media.example.org", "https://media.example.org"),
            (
                "media.example.org/jellyfin",
                "https://media.example.org/jellyfin",
            ),
            ("media.example.org:8920", "https://media.example.org:8920"),
            ("media.example.org:8096", "http://media.example.org:8096"),
            // What was typed whole stays as it was typed, wrong or not.
            (" http://a.b ", "http://a.b"),
            ("ftp://a.b", "ftp://a.b"),
            ("", ""),
        ] {
            assert_eq!(with_scheme(typed), asked);
        }
    }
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
            app::field::bind_keys(cx);
            let form = SignInForm::new(&address, &user, cx);
            window.focus(&form.focus, cx);
            form
        });
        cx.run_until_parked();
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
        view.read_with(cx, |form, cx| [0, 1, 2].map(|index| form.text(index, cx)))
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
        assert!(view.read_with(cx, |form, cx| {
            form.summary(cx).contains("User name is missing")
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
        // The address goes off with the beginning nobody typed on the board.
        assert_eq!(
            *sent.borrow(),
            [("http://qW".to_owned(), "w_x".to_owned(), "_".to_owned())]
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
            view.read_with(cx, |form, cx| form.summary(cx).contains(what))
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

    fn server(name: &str, address: &str) -> NearbyServer {
        NearbyServer {
            id: name.to_owned(),
            address: address.to_owned(),
            name: name.to_owned(),
        }
    }

    fn on(view: &Entity<SignInForm>, cx: &mut VisualTestContext) -> Option<usize> {
        view.read_with(cx, |form, _| form.picking)
    }

    #[gpui::test]
    fn who_was_here_and_servers_found_are_offered_above_the_fields(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("", "", cx);
        // Nothing offered: nothing to be on, and nothing to take.
        cx.simulate_keystrokes("left right up down");
        assert!(cx.debug_bounds("offer-0").is_none());
        assert_eq!(on(&view, cx), None);

        // Servers answer: the keys go there, since nothing was typed. Heard again, a server
        // is offered once, and nothing is filled in for having been found.
        view.update(cx, |form, cx| {
            form.found(server("Living room", "http://10.0.0.2:8096"), cx);
            form.found(server("Attic", "http://10.0.0.3:8096"), cx);
            form.found(server("Living room", "http://10.0.0.2:8096"), cx);
        });
        assert!(cx.debug_bounds("offer-1").is_some() && cx.debug_bounds("offer-2").is_none());
        assert_eq!(on(&view, cx), Some(0));
        assert_eq!(fields(&view, cx)[0], "");

        // Right, and round; accept on a controller takes the server, and what is typed next
        // is the name.
        cx.simulate_keystrokes("right right right padaccept a");
        assert_eq!(fields(&view, cx), ["http://10.0.0.3:8096", "a", ""]);
        assert_eq!(on(&view, cx), None);
        // Up from the first field is the row, down from it the first field again.
        cx.simulate_keystrokes("up up");
        assert_eq!(on(&view, cx), Some(0));
        cx.simulate_keystrokes("down");
        assert_eq!(on(&view, cx), None);
        // A click takes the one clicked.
        let at = cx.debug_bounds("offer-0").unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(fields(&view, cx), ["http://10.0.0.2:8096", "a", ""]);
        // What is typed on the row goes to the field the keys came from, and backspace only
        // goes back there.
        cx.simulate_keystrokes("up up b up backspace");
        assert_eq!(fields(&view, cx)[0], "http://10.0.0.2:8096b");
        assert_eq!(on(&view, cx), None);

        // Who signed in before comes first, whoever is in the fields last. Enter on the
        // first signs in as that one at once, with no password.
        let kept = |user: &str| Kept {
            address: "http://h:1".to_owned(),
            server: "Home".to_owned(),
            user: user.to_owned(),
        };
        view.update(cx, |form, cx| {
            form.fill(ADDRESS, "http://h:1", cx);
            form.fill(USER, "ana", cx);
            form.offer(vec![kept("ana"), kept("bo")], cx);
        });
        assert!(cx.debug_bounds("offer-3").is_some() && cx.debug_bounds("offer-4").is_none());
        assert!(view.read_with(cx, |form, cx| form.summary(cx).contains("kept=2 nearby=2")));
        cx.simulate_keystrokes("up enter");
        let wanted = ("http://h:1".to_owned(), "bo".to_owned(), String::new());
        assert_eq!(*sent.borrow(), [wanted]);
    }

    #[gpui::test]
    fn the_keys_go_to_what_is_offered_only_while_nothing_was_typed(cx: &mut TestAppContext) {
        let (view, _, cx) = form("", "", cx);
        let asked: Rc<RefCell<Vec<String>>> = Rc::default();
        let heard = asked.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, asked: &ByCode, _| {
                heard.borrow_mut().push(asked.address.clone());
            })
            .detach();
        });

        cx.simulate_keystrokes("h");
        view.update(cx, |form, cx| {
            form.found(server("Living room", "http://10.0.0.2:8096"), cx);
        });
        assert_eq!(on(&view, cx), None);
        cx.simulate_keystrokes("backspace");
        view.update(cx, |form, cx| {
            form.found(server("Attic", "http://10.0.0.3:8096"), cx);
        });
        assert_eq!(on(&view, cx), Some(0));

        // North on a server asks that one for a code: nothing was typed at all.
        cx.simulate_keystrokes("right padnorth");
        assert_eq!(*asked.borrow(), ["http://10.0.0.3:8096"]);
        assert_eq!(fields(&view, cx)[0], "http://10.0.0.3:8096");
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

    #[gpui::test]
    fn a_field_has_a_caret_to_move_and_the_password_can_be_looked_at(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("http://a.b", "", cx);
        let shown = |cx: &mut VisualTestContext| {
            view.read_with(cx, |form, cx| form.fields[PASSWORD].read(cx).revealed())
        };
        // Left and right go through the text of the field the keys are in, and what is
        // typed goes where they went.
        cx.simulate_keystrokes("a a left n right tab s e c r e t home shift-s");
        assert_eq!(fields(&view, cx), ["http://a.b", "ana", "Ssecret"]);
        // The password shows when asked: by its key, by a click, and by the one button a
        // controller has left over while the board of keys is there.
        assert!(!shown(cx));
        cx.simulate_keystrokes(REVEAL_KEY.0);
        assert!(shown(cx));
        let button = cx.debug_bounds("reveal").unwrap().center();
        cx.simulate_click(button, Modifiers::none());
        assert!(!shown(cx));
        cx.simulate_keystrokes("padaccept padselect");
        assert!(shown(cx) && cx.debug_bounds("keyboard").is_some());
        // The board types where the caret was left, and its arrows are its own.
        cx.simulate_keystrokes("left padaccept padstart");
        assert_eq!(fields(&view, cx)[PASSWORD], "Sqsecret");
        // Sent off, the next password is not shown unasked.
        cx.simulate_keystrokes("enter");
        assert_eq!(sent.borrow()[0].2, "Sqsecret");
        assert!(!shown(cx));
    }

    #[test]
    fn what_went_wrong_is_said_plainly_by_the_field_it_is_about() {
        use jellyfin::Error;
        // As the rest of the program words them: what was being done, then the cause.
        let said = |cause: Error| {
            plainly(
                &format!("asking the server who it is: {cause}"),
                "http://there:1",
            )
        };
        let (about, words) = said(Error::Network("error sending request".to_owned()));
        assert_eq!(about, Some(ADDRESS));
        assert!(
            words.starts_with("No server answered at http://there:1."),
            "{words}"
        );
        // Nothing of how the request failed inside.
        assert!(!words.contains("error sending request"));
        for cause in [
            Error::Decode("eof".to_owned()),
            Error::Status(502),
            Error::NotFound,
        ] {
            assert_eq!(said(cause).0, Some(ADDRESS));
        }
        // An address without how to reach it, as the client refuses it.
        let unwritten = Error::Invalid("server address: relative URL without a base".to_owned());
        let (about, words) = plainly(&unwritten.to_string(), "there:1");
        assert_eq!(about, Some(ADDRESS));
        assert!(words.contains("http://"), "{words}");
        let (about, _) = plainly(&format!("signing in: {}", Error::Unauthorized), "");
        assert_eq!(about, Some(PASSWORD));
        assert_eq!(plainly("User name is missing", "").0, Some(USER));
        // What is about no field is said as it came.
        let odd = "this server gives out no codes to sign in with";
        assert_eq!(plainly(odd, ""), (None, odd.to_owned()));
    }

    #[gpui::test]
    fn the_size_is_to_pick_before_anybody_is_signed_in(cx: &mut TestAppContext) {
        let (_form, sent, cx) = form("", "", cx);
        let step = |cx: &mut VisualTestContext| cx.update(|_, cx| size::picked(cx).screen());
        let [smaller, bigger] = SIZE_KEYS.map(|(key, _)| key);
        assert_eq!(step(cx), 0);
        // By its keys, which type nothing, and no further than the ends.
        cx.simulate_keystrokes(bigger);
        cx.simulate_keystrokes(bigger);
        assert_eq!(step(cx), 2);
        cx.simulate_keystrokes(smaller);
        cx.simulate_keystrokes(smaller);
        cx.simulate_keystrokes(smaller);
        assert_eq!(step(cx), 0);
        // By a controller, whose bumpers do nothing else here.
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        press(pad::Button::RightBumper, cx);
        assert_eq!(step(cx), 1);
        press(pad::Button::LeftBumper, cx);
        assert_eq!(step(cx), 0);
        // And by a click on a step.
        let steps = cx.debug_bounds("size-steps").unwrap();
        cx.simulate_click(
            gpui::point(steps.right() - gpui::px(4.), steps.center().y),
            Modifiers::none(),
        );
        assert_eq!(step(cx), size::STEPS - 1);
        // Nothing of it was typed, or sent.
        assert!(sent.borrow().is_empty());
    }
}
