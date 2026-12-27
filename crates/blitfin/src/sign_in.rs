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
use app::parts::{self, Fill, Mark};
use app::theme;
use app::{Icon, legend, pad, size, size::sized};
use futures::StreamExt as _;
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyBinding, KeyDownEvent,
    MouseButton, Stateful, Task, Window, actions, div, prelude::*, px, rgb, rgba,
};
use jellyfin::NearbyServer;
use std::{net::SocketAddr, time::Duration};

actions!(
    sign_in,
    [
        NextField,
        PreviousField,
        Leave,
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
/// How many characters a code to sign in with has, as the server gives them out.
const CODE_LENGTH: usize = 6;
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
        // Back from the form, where nothing deeper takes it: an app is left
        // (docs/decisions/0080), and nothing happens anywhere else.
        KeyBinding::new("escape", Leave, context),
        KeyBinding::new("padback", Leave, context),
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
/// What a button on the screen has a cap for is not said again here.
const PAD_LEGEND: [(pad::Button, &str); 2] = [
    // Both ways, said as one.
    (pad::Button::Up, "↓ field"),
    (pad::Button::Accept, "type"),
];
/// And while they are on what is offered above the fields.
const PAD_OFFERED: [(pad::Button, &str); 2] =
    [(pad::Button::Up, "↓ field"), (pad::Button::Accept, "pick")];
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
    /// A code was asked for and has not come yet: its place shows meanwhile, empty, so
    /// that whoever asked sees at once that it was heard (docs/decisions/0089).
    asking: bool,
    /// The board of keys, while somebody types with a controller.
    keyboard: Option<Keyboard>,
    /// Who signed in from here before and was not signed out: offered, to go back to.
    kept: Vec<Kept>,
    /// The servers that answered on the network, in the order they did: offered after those.
    nearby: Vec<NearbyServer>,
    /// Which of what is offered the keys are on, counted through both; `None` while they
    /// are on a field.
    picking: Option<usize>,
    /// Which of the two buttons under the fields the keys are on, the one that sends the
    /// form off or the one for a code: the ways to move go on to them from the last
    /// field, for whoever has no key for the second (docs/decisions/0081).
    button: Option<usize>,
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
                (this.problem, this.picking, this.button) = (None, None, None);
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
            asking: false,
            keyboard: None,
            kept: Vec::new(),
            nearby: Vec::new(),
            picking: None,
            button: None,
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
        self.asking = false;
        (self.current, self.picking) = (about.unwrap_or(PASSWORD), None);
        self.button = None;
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
            } else if let Some(button) = self.button {
                format!(" button={}", ["submit", "with-code"][button.min(1)])
            } else if self.code.is_some() {
                " code=shown".to_owned()
            } else if self.asking {
                " code=asked".to_owned()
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
        self.asking = true;
        cx.emit(ByCode { address });
        cx.notify();
    }

    /// The server gave a code: it is shown until it has been let in, or is given up.
    pub(crate) fn show_code(&mut self, code: String, cx: &mut Context<Self>) {
        (self.code, self.asking) = (Some(code), false);
        cx.notify();
    }

    /// How many steps in from the form the user is: one, at a code. What a browser's own
    /// way back counts (docs/decisions/0089).
    pub(crate) fn depth(&self) -> usize {
        usize::from(self.code.is_some() || self.asking)
    }

    /// Gives the code up, or the asking for one: the form is the user's again.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        let asked = std::mem::take(&mut self.asking);
        if self.code.take().is_some() || asked {
            self.busy = false;
            cx.emit(Cancelled);
            cx.notify();
        }
    }

    /// From one stop to the next and round, as they stand from the top: the row of what is
    /// offered, if there is one, as one stop; the fields; the two buttons. With the board
    /// of keys on screen there are the fields only.
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let fields = self.fields.len();
        let board = self.keyboard.is_some();
        let row = usize::from(self.offers() > 0 && !board);
        let count = row + fields + if board { 0 } else { 2 };
        let at = match (self.picking.take(), self.button.take()) {
            (Some(_), _) => 0,
            (None, Some(button)) => row + fields + button,
            (None, None) => row + self.current,
        };
        let to = (at + if forward { 1 } else { count - 1 }) % count;
        if to < row {
            self.picking = Some(0);
        } else if to < row + fields {
            self.current = to - row;
        } else {
            self.button = Some(to - row - fields);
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
        (self.picking, self.button, self.problem) = (None, None, None);
        self.fields[self.current].update(cx, |field, cx| field.insert(text, cx));
        cx.notify();
    }

    /// Whether the field the keys are on is to have them itself: nothing else here does.
    fn in_field(&self) -> bool {
        let elsewhere = self.picking.is_some() || self.keyboard.is_some() || self.code.is_some();
        !self.busy && !elsewhere && self.button.is_none()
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
        match (self.picking, self.button) {
            (Some(index), _) => self.pick(index, cx),
            // The button for a code, while the keys are on it.
            (None, Some(1)) => self.by_code(cx),
            (None, None) => {
                // From a field with an empty one after it, on to that one, and nothing is
                // said to be missing: a keyboard on screen has this for its key to go on
                // (docs/decisions/0081). From the last, or with the rest filled in, in.
                let after = (self.current + 1..=PASSWORD)
                    .find(|field| self.text(*field, cx).is_empty())
                    .filter(|_| !self.busy);
                match after {
                    Some(field) => {
                        (self.current, self.problem) = (field, None);
                        cx.notify();
                    }
                    None => self.submit(cx),
                }
            }
            _ => self.submit(cx),
        }
    }

    /// A controller's button for typing: the board of keys, or what is offered there.
    fn keys(&mut self, cx: &mut Context<Self>) {
        // On a button it presses that.
        if self.button.is_some() {
            return self.accept(cx);
        }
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
        let ringed = current && self.picking.is_none() && self.button.is_none();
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
        // television there is no other way to see a slip. An eye, lit while it shows.
        let reveal = (index == PASSWORD).then(|| {
            let revealed = self.fields[PASSWORD].read(cx).revealed();
            let colour = if revealed {
                theme::VOLT
            } else {
                theme::TEXT_QUIET
            };
            div()
                .id("reveal")
                .debug_selector(|| "reveal".to_owned())
                .flex_none()
                .h_full()
                .px(sized(12.))
                .flex()
                .items_center()
                .gap(sized(8.))
                .cursor_pointer()
                .hover(|style| style.bg(rgba(theme::ROW_LIT)))
                .active(|style| style.bg(rgba(theme::ROW_PRESSED)))
                .child(Icon::Eye.sized(20., colour))
                .children(legend::press(pad::Button::Select, cx))
                .on_click(cx.listener(|this, _, _, cx| this.reveal(cx)))
        });
        div()
            .id(("field", index))
            .debug_selector(|| format!("field-{index}"))
            .flex()
            .flex_col()
            .gap(sized(6.))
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
                    .text_size(sized(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT_SOFT))
                    .child(LABELS[index]),
            )
            .child(
                div()
                    .h(sized(46.))
                    .flex()
                    .items_center()
                    .rounded(sized(8.))
                    .overflow_hidden()
                    .bg(rgb(theme::RAISED))
                    // White and heavier around the one that is typed into.
                    .map(|field| {
                        if ringed {
                            field.border_2().border_color(rgb(theme::WHITE))
                        } else if wrong.is_some() {
                            field.border_1().border_color(rgb(theme::WRONG))
                        } else {
                            field.border_1().border_color(rgb(theme::LINE_STRONG))
                        }
                    })
                    .child(self.fields[index].clone())
                    .children(reveal),
            )
            .children(wrong.map(|said| {
                div()
                    .debug_selector(|| "wrong".to_owned())
                    .text_size(sized(13.))
                    .text_color(rgb(theme::WRONG))
                    .child(said)
            }))
    }

    /// Somebody who signed in from here before, to go back to: their face, their name
    /// and where, to click, or to be on with the keys and have the line around.
    fn who_box(
        &self,
        index: usize,
        kept: &Kept,
        points: f32,
        placed: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = self.picking == Some(index);
        let face = div().child(parts::face(&kept.user, points));
        div()
            .id(("offer", index))
            .debug_selector(move || format!("offer-{index}"))
            .flex_none()
            .w(sized(points + 16.))
            .flex()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .active(|style| style.opacity(0.7))
            .child(parts::ringed(face, on, points * 0.22))
            .child(
                div()
                    .pt(sized(8.))
                    .w_full()
                    .truncate()
                    .text_center()
                    .text_size(sized(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if on { theme::TEXT } else { theme::TEXT_SOFT }))
                    .child(kept.user.clone()),
            )
            .children(placed.then(|| {
                div()
                    .w_full()
                    .truncate()
                    .text_center()
                    .text_size(sized(12.))
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(kept.server.clone())
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)))
    }

    /// A server that answered on the network, to click, or to be on with the keys.
    fn offer_box(&self, index: usize, label: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let chip = parts::chip(("offer", index), false)
            .debug_selector(move || format!("offer-{index}"))
            .max_w(sized(300.))
            .child(Icon::Server.sized(16., theme::TEXT_SOFT))
            .child(div().min_w_0().truncate().child(label))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)));
        parts::ringed(chip, self.picking == Some(index), 18.)
    }
}

/// A window at least this wide has, beside the form, what the program is for.
const WALL_FROM: f32 = 760.;
/// And one lower than this has room for one field only: what a keyboard on screen leaves
/// of a television's 540, or of a phone held sideways.
const ONE_FIELD_UNDER: f32 = 360.;

impl Render for SignInForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selecting = parts::selecting(window);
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
        let (off, current) = (
            self.busy || self.code.is_some() || self.asking,
            self.current,
        );
        let picking = self.picking.is_some();
        let on_a_field = !picking && self.button.is_none();
        for (index, field) in self.fields.iter().enumerate() {
            field.update(cx, |field, cx| {
                field.turn_off(off, cx);
                // Where the next character goes shows while the keys are elsewhere too.
                field.hold_caret(index == current && on_a_field, cx);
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
        // What the system's keyboard leaves of the window. A browser on a phone keeps the
        // page as high as it was and says which part of it still shows: the form is laid
        // out in that part, or the field typed into is under the keyboard.
        let all = window.viewport_size().height;
        let seen = window.visual_viewport_bounds();
        let (above, below) = if seen.size.height > px(0.) {
            (seen.top().max(px(0.)), (all - seen.bottom()).max(px(0.)))
        } else {
            (px(0.), px(0.))
        };
        // The board of keys takes most of the window while it is there. So does the
        // system's own keyboard on a screen no higher than a television's, or a phone's
        // on its side: what is left over it has room for the one field that is typed
        // into and for nothing else.
        let height = f32::from(all - above - below) / size::times(window);
        let board = self.keyboard.is_some();
        let typing = board || height < ONE_FIELD_UNDER;
        let kind = cx
            .try_global::<pad::InUse>()
            .map_or(pad::Kind::default(), |in_use| in_use.0);
        // Beside the form, where there is room: whose program this is, and who was here.
        let width = f32::from(window.viewport_size().width) / size::times(window);
        let walled = width >= WALL_FROM && !typing;
        // The one button of the screen. Sent off, it says so and is nothing to press.
        let submit = parts::button("submit", if self.busy { Fill::Plain } else { Fill::White })
            .debug_selector(|| "submit".to_owned())
            .w_full()
            .when(self.busy, |button| {
                button.text_color(rgb(theme::TEXT_QUIET))
            })
            // Something that moves while it is on its way: a server far off, or none
            // at the address, takes its time to say so.
            .children(self.busy.then(|| parts::waiting(Mark::Blitfin, 16.)))
            .child(if self.busy {
                "Signing in…"
            } else {
                "Sign in"
            })
            // What sends the form off, for somebody at a controller: the keys have enter,
            // as in every form.
            .children(
                (!self.busy)
                    .then(|| legend::press_on_fill(pad::Button::Start, cx))
                    .flatten(),
            )
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)));
        let on_button = |button| self.button == Some(button) && !self.busy;
        let submit = parts::ringed(submit, on_button(0), 8.);
        let soft = rgb(theme::TEXT_SOFT);
        let quiet = rgb(theme::TEXT_QUIET);
        let with_code = parts::button("with-code", Fill::Plain)
            .debug_selector(|| "with-code".to_owned())
            .w_full()
            .child(Icon::Code.sized(18., theme::TEXT))
            .child("Use a code from another device")
            .children(legend::press(pad::Button::North, cx))
            .on_click(cx.listener(|this, _, _, cx| this.by_code(cx)));
        let with_code = parts::ringed(with_code, on_button(1), 8.);
        let rule = || div().flex_1().h(px(1.)).bg(rgb(theme::LINE));
        let or = div()
            .flex()
            .items_center()
            .gap(sized(12.))
            .text_size(sized(13.))
            .text_color(quiet)
            .child(rule())
            .child("or")
            .child(rule());
        let heading = |words: &'static str| {
            div()
                .text_size(sized(22.))
                .font_weight(FontWeight::BOLD)
                .child(words)
        };
        // A code on screen takes the place of the fields: there is nothing to fill in.
        // Its place is there from when it was asked for, the boxes empty until it comes.
        let asked = self.asking.then(|| " ".repeat(CODE_LENGTH));
        let came = self.code.is_some();
        let waiting = self.code.clone().or(asked).map(|code| {
            // A box to a character: to read from across a room, and to type one by one.
            let boxes = code.chars().map(|character| {
                div()
                    .w(sized(40.))
                    .h(sized(52.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(sized(8.))
                    .bg(rgb(theme::RAISED))
                    .text_size(sized(28.))
                    .font_weight(FontWeight::BOLD)
                    .child(character.to_string())
            });
            let give_up = parts::button("give-up", Fill::Plain)
                .debug_selector(|| "give-up".to_owned())
                .child("Give up")
                .children(legend::press(pad::Button::Back, cx))
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)));
            [
                heading("Sign in with a code"),
                div().text_color(soft).child(
                    "On a device that is signed in to this server, open Quick Connect and enter",
                ),
                div()
                    .debug_selector(move || if came { "code" } else { "code-asked" }.to_owned())
                    .py(sized(4.))
                    .flex()
                    .gap(sized(6.))
                    .children(boxes),
                div()
                    .flex()
                    .items_center()
                    .gap(sized(12.))
                    .child(parts::waiting(Mark::Blitfin, 20.))
                    .child(div().flex_1().text_color(quiet).child(if came {
                        "Waiting to be let in."
                    } else {
                        "Asking the server for a code."
                    }))
                    .child(give_up),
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
        // answered. One row to the keys, two to the eye.
        let face = if walled { 104. } else { 56. };
        // Whose server, said once where all of them are one server's.
        let one_server = (self.kept.first())
            .filter(|first| self.kept.iter().all(|kept| kept.server == first.server))
            .map(|first| first.server.clone());
        let was_here: Vec<_> = (self.kept.iter().enumerate())
            .map(|(index, kept)| self.who_box(index, kept, face, one_server.is_none(), cx))
            .collect();
        let back = !was_here.is_empty() && !coded;
        let found: Vec<_> = (self.nearby.iter().enumerate())
            .map(|(index, server)| self.offer_box(self.kept.len() + index, server.name.clone(), cx))
            .collect();
        // On the wall the faces stand under words of the wall's own size.
        let offered = |title: Option<&'static str>, boxes: Vec<Stateful<Div>>| {
            (!boxes.is_empty() && !typing && !coded).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(sized(10.))
                    .children(title.map(|title| {
                        div()
                            .text_size(sized(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(soft)
                            .child(title)
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            // Room for the line around the one the keys are on.
                            .p(sized(6.))
                            .gap(sized(12.))
                            .children(boxes),
                    )
            })
        };
        let was_here = offered((!walled).then_some("Who is watching?"), was_here).map(|faces| {
            faces.children(one_server.map(|server| {
                div()
                    .px(sized(6.))
                    .text_size(sized(13.))
                    .text_color(quiet)
                    .child(server)
            }))
        });
        let found = offered(Some("On this network"), found);
        let (on_wall, in_form) = if walled {
            (vec![was_here, found], vec![])
        } else {
            (vec![], vec![was_here, found])
        };
        // How big everything is drawn, in the corner, for somebody at a controller: a
        // television is met here first, and the list that has this is behind signing in.
        // At a desk the keys every program makes things bigger with do it, unsaid.
        let at_pad = cx.has_global::<pad::InUse>();
        let sizing = (at_pad && !typing && !coded).then(|| {
            let pick = cx.listener(|_, step: &usize, _, cx| {
                size::pick_screen(*step, cx);
                cx.notify();
            });
            div()
                .flex()
                .items_center()
                .gap(sized(8.))
                .text_size(sized(13.))
                .text_color(quiet)
                .child("Size")
                .child(size::steps("size-steps", size::picked(cx).screen(), pick))
                .children(legend::press(pad::Button::LeftBumper, cx))
                .children(legend::press(pad::Button::RightBumper, cx))
        });
        // What a controller's buttons do here, once one has been used, in a band across the
        // bottom as every other screen has it, the size of things at its end. The keys
        // need no line: the form says what it takes.
        let line = (!typing && !coded)
            .then(|| legend::line(says, &[], cx))
            .flatten();
        let band = (line.is_some() || sizing.is_some()).then(|| {
            div()
                .flex_none()
                .h(sized(52.))
                .px(sized(20.))
                .flex()
                .items_center()
                .gap(sized(16.))
                .overflow_hidden()
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .child(div().flex_1())
                .children(line)
                .child(div().flex_1().flex().justify_end().children(sizing))
        });
        // A window no higher than the least one has no room for all the form says.
        let low = height < 600.;
        let form = div()
            .w_full()
            .max_w(sized(400.))
            // In the middle of its panel while there is room, and from the top when not.
            .m_auto()
            // As far from a narrow window's sides as everything is.
            .px(sized(if width < size::NARROW {
                size::edge(width)
            } else {
                32.
            }))
            .py(sized(if low { 16. } else { 24. }))
            .flex()
            .flex_col()
            .gap(sized(14.))
            // The board takes the room of the heading and the button while it is there.
            .when(!typing && !coded, |form| {
                form.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(sized(2.))
                        .child(heading("Sign in"))
                        .children(
                            (!low).then(|| div().text_color(quiet).child("to a Jellyfin server")),
                        ),
                )
            })
            .children(in_form.into_iter().flatten())
            // The fields and the buttons stand back while somebody offered is lit: the
            // keys are there, and enter takes that one.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(sized(14.))
                    // Not under a finger, where nobody is lit.
                    .when(picking && !self.busy && selecting, |fields| {
                        fields.opacity(0.4)
                    })
                    // Over the board of keys there is room for the one field that is
                    // typed into.
                    .when(!coded, |form| {
                        let current = self.current;
                        form.children(
                            (fields.into_iter().enumerate())
                                .filter(|(index, _)| !typing || *index == current)
                                .map(|(_, field)| field),
                        )
                    })
                    .when(!typing && !coded, |form| {
                        form.child(div().pt(sized(4.)).child(submit))
                            .child(or)
                            .child(with_code)
                    }),
            )
            .children(waiting.into_iter().flatten())
            .children((!note.is_empty()).then(|| {
                div()
                    .text_size(sized(13.))
                    .text_color(if wrong {
                        rgb(theme::WRONG)
                    } else {
                        rgb(theme::TEXT_QUIET)
                    })
                    .child(note)
            }));
        // The wall: what the program is for, or who was here, to go back to.
        let wall = walled.then(|| {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .relative()
                .overflow_hidden()
                // The mark again, across the wall and faint.
                .child(
                    div()
                        .absolute()
                        .top(sized(-60.))
                        .right(sized(-80.))
                        .opacity(0.07)
                        .child(parts::mark(Mark::Blitfin, if back { 320. } else { 560. })),
                )
                .child(
                    div()
                        .absolute()
                        .left(sized(48.))
                        .right(sized(48.))
                        .bottom(sized(48.))
                        .flex()
                        .flex_col()
                        .gap(sized(18.))
                        .child(parts::wordmark(Mark::Blitfin, 28.))
                        .child(parts::title(
                            if back {
                                "Who is watching?"
                            } else {
                                "Your films and shows, from your own server."
                            },
                            52.,
                        ))
                        .children(on_wall.into_iter().flatten()),
                )
        });
        div()
            .size_full()
            .pt(above)
            .pb(below)
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .text_color(rgb(theme::TEXT))
            .track_focus(&self.focus)
            .key_context(if coded {
                WAITING
            } else if board {
                TYPING
            } else {
                CONTEXT
            })
            .on_action(cx.listener(|_, _: &Smaller, _, cx| resize(false, cx)))
            .on_action(cx.listener(|_, _: &Bigger, _, cx| resize(true, cx)))
            .on_action(cx.listener(|this, _: &Code, _, cx| this.by_code(cx)))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.cancel(cx)))
            .on_action(|_: &Leave, _, _| platform::leave())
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
                div().flex_1().min_h_0().flex().children(wall).child(
                    div()
                        .id("form")
                        .h_full()
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        // A panel of its own beside the wall, and all there is
                        // without one.
                        .map(|panel| {
                            if walled {
                                panel
                                    .flex_none()
                                    .w(sized(420.))
                                    .bg(rgb(theme::SHELF))
                                    .border_l_1()
                                    .border_color(rgb(theme::LINE))
                            } else {
                                panel.flex_1()
                            }
                        })
                        .child(form),
                ),
            )
            .children(band)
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
        // The code's place is there at once, empty: a server may take its time, and
        // whoever asked sees that it was heard. It can be given up already.
        assert!(cx.debug_bounds("code").is_none());
        assert!(cx.debug_bounds("code-asked").is_some() && cx.debug_bounds("field-0").is_none());
        assert!(cx.debug_bounds("give-up").is_some() && says("code=asked", cx));
        cx.simulate_keystrokes("padback");
        assert_eq!(given_up.get(), 1);
        assert!(cx.debug_bounds("code-asked").is_none() && cx.debug_bounds("field-0").is_some());
        assert!(says("busy=false", cx));
        cx.simulate_keystrokes("padnorth");
        assert_eq!(asked.borrow().len(), 2);

        // The code takes the fields' place, and nothing is typed or sent off meanwhile.
        view.update(cx, |form, cx| form.show_code("123456".to_owned(), cx));
        assert!(cx.debug_bounds("code").is_some() && cx.debug_bounds("field-0").is_none());
        assert!(cx.debug_bounds("code-asked").is_none() && says("code=shown", cx));
        cx.simulate_keystrokes("x enter shift-enter");
        assert!(sent.borrow().is_empty());
        assert_eq!(asked.borrow().len(), 2);
        // Back gives it up: the form again, as it was.
        cx.simulate_keystrokes("padback");
        assert_eq!(given_up.get(), 2);
        assert!(cx.debug_bounds("code").is_none() && cx.debug_bounds("field-0").is_some());
        assert_eq!(fields(&view, cx), ["http://a.b", "", ""]);

        // A click on the line under the button asks as well. A server that gives no codes:
        // the form says so and is the user's again.
        let at = cx.debug_bounds("with-code").unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(asked.borrow().len(), 3);
        view.update(cx, |form, cx| form.refused("no codes here".to_owned(), cx));
        assert!(says("no codes here", cx) && !says("code=shown", cx) && !says("code=asked", cx));
        assert!(cx.debug_bounds("code-asked").is_none() && cx.debug_bounds("field-0").is_some());
        cx.simulate_keystrokes("escape");
        assert_eq!(given_up.get(), 2);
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
    fn the_ways_to_move_go_on_to_the_two_buttons_and_enter_presses_them(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("http://a.b", "n", cx);
        let asked: Rc<RefCell<Vec<String>>> = Rc::default();
        let heard = asked.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, asked: &ByCode, _| {
                heard.borrow_mut().push(asked.address.clone());
            })
            .detach();
        });
        let on = |cx: &mut VisualTestContext| view.read_with(cx, |form, _| form.button);

        // From the last field to the button that sends off, to the one for a code, and
        // round to the first field; and back the same way.
        assert_eq!(on(cx), None);
        cx.simulate_keystrokes("down");
        assert_eq!(on(cx), Some(0));
        cx.simulate_keystrokes("down");
        assert_eq!(on(cx), Some(1));
        cx.simulate_keystrokes("down");
        assert_eq!(on(cx), None);
        assert_eq!(view.read_with(cx, |form, _| form.current), ADDRESS);
        cx.simulate_keystrokes("up up");
        assert_eq!(on(cx), Some(0));
        // What is typed is still for the field the keys were on last, and takes them
        // back to it.
        cx.simulate_keystrokes("x");
        assert_eq!(on(cx), None);
        assert_eq!(fields(&view, cx), ["http://a.bx", "n", ""]);
        // Enter on the button for a code asks for one; nothing was sent off.
        cx.simulate_keystrokes("up enter");
        assert_eq!(*asked.borrow(), ["http://a.bx"]);
        assert!(sent.borrow().is_empty());
    }

    #[gpui::test]
    fn enter_goes_on_to_the_next_empty_field_before_it_sends_off(cx: &mut TestAppContext) {
        let (view, sent, cx) = form("", "", cx);
        let at = |cx: &mut VisualTestContext| {
            view.read_with(cx, |form, _| (form.current, form.problem.clone()))
        };
        // On to the name, and nothing is said to be missing.
        cx.simulate_keystrokes("a . b enter");
        assert_eq!(at(cx), (USER, None));
        cx.simulate_keystrokes("n enter");
        assert_eq!(at(cx), (PASSWORD, None));
        assert!(sent.borrow().is_empty());
        // From the last field it is sent off, with no password too.
        cx.simulate_keystrokes("enter");
        assert_eq!(sent.borrow().len(), 1);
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
