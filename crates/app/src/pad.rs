//! Game controllers.
//!
//! What a controller sends becomes keystrokes for the window, so a screen says what a button
//! does there the way it says what a key does: with a binding in its key context. The ways to
//! move, which are the D-pad and both sticks, are the arrow keys. Every other button is a key
//! of its own that no keyboard has (`padaccept`, `padback` and so on, [`Button::key`]), which
//! also keeps a button from ever typing a letter into a field (docs/decisions/0035).

use futures::channel::mpsc;
use gilrs::{Axis, EventType, GamepadId, Gilrs};
use gpui::{AnyWindowHandle, App, AppContext, Keystroke, Window};
use std::{collections::HashMap, time::Duration};
use web_time::Instant;

/// A button, by what it is for rather than by what is printed on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    /// The D-pad, or either stick pushed that way.
    Up,
    Down,
    Left,
    Right,
    /// Of the four on the right, the two lower ones: which is which goes by the controller's
    /// [`Kind`].
    Accept,
    Back,
    /// The left one and the top one of those four.
    West,
    North,
    /// The upper pair on the far edge, then the lower pair.
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    /// The two small ones in the middle, left then right.
    Select,
    Start,
    /// A stick pressed in.
    LeftStick,
    RightStick,
}

impl Button {
    pub const ALL: [Self; 16] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Accept,
        Self::Back,
        Self::West,
        Self::North,
        Self::LeftBumper,
        Self::RightBumper,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::Select,
        Self::Start,
        Self::LeftStick,
        Self::RightStick,
    ];

    /// What a scripted run calls it after `pad:`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Accept => "accept",
            Self::Back => "back",
            Self::West => "west",
            Self::North => "north",
            Self::LeftBumper => "lb",
            Self::RightBumper => "rb",
            Self::LeftTrigger => "lt",
            Self::RightTrigger => "rt",
            Self::Select => "select",
            Self::Start => "start",
            Self::LeftStick => "ls",
            Self::RightStick => "rs",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|button| button.name() == name)
    }

    /// The key it is to the window: an arrow key for a way to move, else a key of its own
    /// name to bind in a key context.
    pub fn key(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Accept => "padaccept",
            Self::Back => "padback",
            Self::West => "padwest",
            Self::North => "padnorth",
            Self::LeftBumper => "padlb",
            Self::RightBumper => "padrb",
            Self::LeftTrigger => "padlt",
            Self::RightTrigger => "padrt",
            Self::Select => "padselect",
            Self::Start => "padstart",
            Self::LeftStick => "padls",
            Self::RightStick => "padrs",
        }
    }
}

/// Whose layout a controller has. It decides which of the two lower buttons on the right
/// accepts, and what the buttons are called.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Also what a controller of no known kind is taken for, and one that reports the way
    /// an Xbox controller does (XInput), whoever made it.
    #[default]
    Xbox,
    PlayStation,
    /// Accepts with the right one of the two, where the others accept with the lower one.
    Nintendo,
}

impl Kind {
    /// From who made the controller (its USB vendor number), else from what it calls itself.
    /// A controller with a switch for how it reports is the kind it reports as.
    pub fn of(name: &str, vendor: Option<u16>) -> Self {
        match vendor {
            Some(0x057e) => return Self::Nintendo,
            Some(0x054c) => return Self::PlayStation,
            Some(0x045e) => return Self::Xbox,
            _ => {}
        }
        let name = name.to_ascii_lowercase();
        let named = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if named(&["nintendo", "switch", "joy-con", "joycon", "pro controller"]) {
            Self::Nintendo
        } else if named(&[
            "playstation",
            "dualsense",
            "dualshock",
            "sony",
            "ps3",
            "ps4",
            "ps5",
        ]) {
            Self::PlayStation
        } else {
            Self::Xbox
        }
    }

    /// What is printed on `button`, or what it is called.
    pub fn label(self, button: Button) -> &'static str {
        use Button as B;
        match (self, button) {
            (_, B::Up) => "↑",
            (_, B::Down) => "↓",
            (_, B::Left) => "←",
            (_, B::Right) => "→",
            (Self::PlayStation, B::Accept) => "✕",
            (Self::PlayStation, B::Back) => "○",
            (Self::PlayStation, B::West) => "□",
            (Self::PlayStation, B::North) => "△",
            (Self::PlayStation, B::LeftBumper) => "L1",
            (Self::PlayStation, B::RightBumper) => "R1",
            (Self::PlayStation, B::LeftTrigger) => "L2",
            (Self::PlayStation, B::RightTrigger) => "R2",
            (Self::PlayStation, B::Select) => "Share",
            (Self::PlayStation, B::Start) => "Options",
            (Self::PlayStation, B::LeftStick) => "L3",
            (Self::PlayStation, B::RightStick) => "R3",
            (_, B::Accept) => "A",
            (_, B::Back) => "B",
            // Nintendo prints X on top and Y on the left; Xbox the other way round.
            (Self::Nintendo, B::West) => "Y",
            (Self::Nintendo, B::North) => "X",
            (Self::Nintendo, B::LeftBumper) => "L",
            (Self::Nintendo, B::RightBumper) => "R",
            (Self::Nintendo, B::LeftTrigger) => "ZL",
            (Self::Nintendo, B::RightTrigger) => "ZR",
            (Self::Nintendo, B::Select) => "−",
            (Self::Nintendo, B::Start) => "+",
            (Self::Xbox, B::West) => "X",
            (Self::Xbox, B::North) => "Y",
            (Self::Xbox, B::LeftBumper) => "LB",
            (Self::Xbox, B::RightBumper) => "RB",
            (Self::Xbox, B::LeftTrigger) => "LT",
            (Self::Xbox, B::RightTrigger) => "RT",
            (Self::Xbox, B::Select) => "View",
            (Self::Xbox, B::Start) => "Menu",
            (_, B::LeftStick) => "LS",
            (_, B::RightStick) => "RS",
        }
    }
}

/// One press of a button, or one more for a way to move that is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub button: Button,
    /// Of the controller it came from.
    pub kind: Kind,
}

/// The controller that was last used, for a screen to say what its buttons do in the
/// controller's own words: a global, there once one was used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InUse(pub Kind);

impl gpui::Global for InUse {}

/// Whether a window takes what controllers press: while it is the window in front, since a
/// controller is everybody's and not the front window's alone as the keyboard is. A window
/// that was never told it is in front takes it too: on Wayland a window is told when it gets
/// the keyboard, and a machine with a controller and no keyboard never tells.
#[derive(Default)]
pub struct InFront {
    was: bool,
}

impl InFront {
    /// `active` is what the window system says of the window now.
    pub fn takes(&mut self, active: bool) -> bool {
        self.was |= active;
        active || !self.was
    }
}

/// Gives a press to a window from outside of it, as the task that hears the reading thread
/// does, if the window takes it (`InFront`). False once the window is gone.
///
/// Through the window's untyped handle: the typed one holds the window's root view for as
/// long as it runs, and the key's handler is that view's own.
pub fn deliver(
    pressed: Press,
    window: AnyWindowHandle,
    front: &std::cell::RefCell<InFront>,
    cx: &mut impl AppContext,
) -> bool {
    let given = window.update(cx, |_, window, cx| {
        if front.borrow_mut().takes(window.is_window_active()) {
            press(pressed, window, cx);
        }
    });
    given.is_ok()
}

/// A line that says what buttons do, in the words of the controller last used, for a screen
/// to show. `None` while no controller has been used.
pub fn legend(says: &[(Button, &str)], cx: &App) -> Option<String> {
    let kind = cx.try_global::<InUse>()?.0;
    let parts: Vec<String> = says
        .iter()
        .map(|(button, what)| format!("{} {what}", kind.label(*button)))
        .collect();
    Some(parts.join("   "))
}

/// What to press for something, for a card to say: `button` as the controller last used
/// has it printed, or `key` while no controller has been used.
pub fn press_name(button: Button, key: &'static str, cx: &App) -> &'static str {
    cx.try_global::<InUse>()
        .map_or(key, |in_use| in_use.0.label(button))
}

/// There while a button's press is on its way as a key, to tell it from a keyboard's.
struct Arriving;

impl gpui::Global for Arriving {}

/// A key was pressed. If it was a keyboard's, no controller is in use any more, and what
/// says what to press says it in keys again. For `App::observe_keystrokes`.
pub fn key_pressed(window: &mut Window, cx: &mut App) {
    if cx.has_global::<Arriving>() {
        return;
    }
    if cx.has_global::<InUse>() {
        cx.remove_global::<InUse>();
        window.refresh();
    }
    if !cx.has_global::<KeysInUse>() {
        cx.set_global(KeysInUse);
        window.refresh();
    }
}

/// There from a key of a keyboard being pressed until the pointer moves: over a picture,
/// what the keys do is said only to somebody at the keys ([`pointer_moved`]).
pub struct KeysInUse;

impl gpui::Global for KeysInUse {}

/// The pointer moved: whoever is there is not at the keys.
pub fn pointer_moved(cx: &mut App) {
    if cx.has_global::<KeysInUse>() {
        cx.remove_global::<KeysInUse>();
    }
}

/// Puts the pointer out of sight until it moves, as over a picture nobody is steering.
///
/// GPUI does that by itself when something is typed, on every system it runs on, and has
/// no other way to ask for it: so something is typed that is nothing, and that nobody is
/// told was a key. Only for a screen without a field to type into: there, nothing typed
/// would take the place of what is selected.
// ponytail: leans on what GPUI does at a typed key; its own call for this, once it has one.
pub fn pointer_away(window: &mut Window, cx: &mut App) {
    let nothing = Keystroke {
        modifiers: gpui::Modifiers::default(),
        key: "pointer-away".to_owned(),
        key_char: Some(String::new()),
    };
    cx.set_global(Arriving);
    window.dispatch_keystroke(nothing, cx);
    cx.remove_global::<Arriving>();
}

/// Gives the window a press as the key it stands for.
pub fn press(press: Press, window: &mut Window, cx: &mut App) {
    if cx.try_global::<InUse>() != Some(&InUse(press.kind)) {
        cx.set_global(InUse(press.kind));
        window.refresh();
    }
    match Keystroke::parse(press.button.key()) {
        Ok(key) => {
            cx.set_global(Arriving);
            window.dispatch_keystroke(key, cx);
            cx.remove_global::<Arriving>();
        }
        // None of the names above is one GPUI refuses; a test goes through them all.
        Err(error) => log::error!("a controller's button is no key: {error}"),
    }
}

/// Which button of ours one of the library's is. `east_accepts` is whether the right one of
/// the two lower buttons accepts.
fn button(physical: gilrs::Button, east_accepts: bool) -> Option<Button> {
    use gilrs::Button as P;
    Some(match physical {
        P::DPadUp => Button::Up,
        P::DPadDown => Button::Down,
        P::DPadLeft => Button::Left,
        P::DPadRight => Button::Right,
        P::South if east_accepts => Button::Back,
        P::East if east_accepts => Button::Accept,
        P::South => Button::Accept,
        P::East => Button::Back,
        P::West => Button::West,
        P::North => Button::North,
        P::LeftTrigger => Button::LeftBumper,
        P::RightTrigger => Button::RightBumper,
        P::LeftTrigger2 => Button::LeftTrigger,
        P::RightTrigger2 => Button::RightTrigger,
        P::Select => Button::Select,
        P::Start => Button::Start,
        P::LeftThumb => Button::LeftStick,
        P::RightThumb => Button::RightStick,
        // The one in the middle belongs to the system; the rest no controller in use has.
        P::Mode | P::C | P::Z | P::Unknown => return None,
    })
}

/// Whether the right one of the two lower buttons accepts on a controller of `kind`.
/// `BLIT_PAD_ACCEPT=east` or `=south` says so for every controller, for one that is taken
/// for the wrong kind.
fn east_accepts(kind: Kind, wish: Option<&str>) -> bool {
    match wish {
        Some("east") => true,
        Some("south") => false,
        _ => kind == Kind::Nintendo,
    }
}

/// How far a stick has to be pushed to count as a press of that way, and how far back it has
/// to come to count as let go. Apart, so a stick held near either does not flutter.
const PUSHED: f32 = 0.6;
const LET_GO: f32 = 0.35;

/// One stick, as the way it is pushed.
#[derive(Default)]
struct Stick {
    x: f32,
    y: f32,
    way: Option<Button>,
}

impl Stick {
    /// Takes a new place along one axis, which is how controllers report, and says which way
    /// was let go of and which was taken, if that changed. Up and right are positive.
    fn moved(&mut self, x: Option<f32>, y: Option<f32>) -> (Option<Button>, Option<Button>) {
        (self.x, self.y) = (x.unwrap_or(self.x), y.unwrap_or(self.y));
        let reach = if self.way.is_some() { LET_GO } else { PUSHED };
        let way = if self.x.abs().max(self.y.abs()) < reach {
            None
        } else if self.x.abs() >= self.y.abs() {
            Some(if self.x < 0. {
                Button::Left
            } else {
                Button::Right
            })
        } else {
            Some(if self.y < 0. {
                Button::Down
            } else {
                Button::Up
            })
        };
        if way == self.way {
            return (None, None);
        }
        (std::mem::replace(&mut self.way, way), way)
    }
}

/// How long a way to move has to be held before it goes on by itself, and how often then.
const REPEAT_AFTER: Duration = Duration::from_millis(400);
const REPEAT_EVERY: Duration = Duration::from_millis(110);

/// The ways to move that are held down, each with when it is to go again.
#[derive(Default)]
struct Held(Vec<(Button, Instant)>);

impl Held {
    fn press(&mut self, button: Button, now: Instant) {
        self.release(button);
        if matches!(
            button,
            Button::Up | Button::Down | Button::Left | Button::Right
        ) {
            self.0.push((button, now + REPEAT_AFTER));
        }
    }

    fn release(&mut self, button: Button) {
        self.0.retain(|(held, _)| *held != button);
    }

    /// Those whose time has come at `now`: each once, however late it is.
    fn due(&mut self, now: Instant) -> Vec<Button> {
        let mut due = Vec::new();
        for (button, next) in &mut self.0 {
            if *next <= now {
                due.push(*button);
                *next = now + REPEAT_EVERY;
            }
        }
        due
    }
}

/// Starts listening to every controller there is or comes to be, on a thread of its own, and
/// hands back what they press. Where controllers cannot be listened to nothing ever comes,
/// and a line in the log says why.
#[cfg(not(target_arch = "wasm32"))]
pub fn listen() -> mpsc::UnboundedReceiver<Press> {
    let (sender, presses) = mpsc::unbounded();
    let thread = std::thread::Builder::new().name("controllers".to_owned());
    let read = move || {
        let Some(mut reader) = Reader::new() else {
            return;
        };
        while !sender.is_closed() {
            // Often while something is held, for it to go again in time; seldom otherwise.
            let wait = if reader.held.0.is_empty() { 500 } else { 20 };
            let event = reader
                .gilrs
                .next_event_blocking(Some(Duration::from_millis(wait)));
            for press in reader.take(event, Instant::now()) {
                let _ = sender.unbounded_send(press);
            }
        }
    };
    if let Err(error) = thread.spawn(read) {
        log::warn!("controllers are not listened to: {error}");
    }
    presses
}

/// The same for a program with a window, wherever it runs.
#[cfg(not(target_arch = "wasm32"))]
pub fn listen_in(_: &App) -> mpsc::UnboundedReceiver<Press> {
    listen()
}

/// A browser has no thread to wait on, and tells nothing by itself: it is asked, for every
/// frame or so, from the UI's own thread. It knows of no controller until a button of one is
/// pressed with the page in front.
#[cfg(target_arch = "wasm32")]
pub fn listen_in(cx: &App) -> mpsc::UnboundedReceiver<Press> {
    let (sender, presses) = mpsc::unbounded();
    cx.spawn(async move |cx| {
        let Some(mut reader) = Reader::new() else {
            return;
        };
        while !sender.is_closed() {
            loop {
                let event = reader.gilrs.next_event();
                let last = event.is_none();
                for press in reader.take(event, Instant::now()) {
                    let _ = sender.unbounded_send(press);
                }
                if last {
                    break;
                }
            }
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;
        }
    })
    .detach();
    presses
}

/// What controllers do, as presses.
struct Reader {
    gilrs: Gilrs,
    /// `BLIT_PAD_ACCEPT`.
    wish: Option<String>,
    held: Held,
    sticks: HashMap<(GamepadId, bool), Stick>,
    /// The kind of the controller last pressed.
    kind: Kind,
}

impl Reader {
    fn new() -> Option<Self> {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => gilrs,
            Err(error) => {
                log::warn!("controllers are not listened to: {error}");
                return None;
            }
        };
        // Those plugged in already are not announced the way one that comes later is.
        for (_, pad) in gilrs.gamepads() {
            let (of, by) = (Kind::of(pad.name(), pad.vendor_id()), pad.mapping_source());
            log::info!("controller there: {} ({of:?}, by {by:?})", pad.name());
        }
        Some(Self {
            gilrs,
            wish: std::env::var("BLIT_PAD_ACCEPT").ok(),
            held: Held::default(),
            sticks: HashMap::new(),
            kind: Kind::default(),
        })
    }

    /// What was pressed by `event`, or with no event by time passing: what is held goes
    /// again.
    fn take(&mut self, event: Option<gilrs::Event>, now: Instant) -> Vec<Press> {
        let pressed = event.and_then(|event| self.did(event, now));
        let pressed: Vec<Button> = pressed.into_iter().chain(self.held.due(now)).collect();
        let kind = self.kind;
        pressed
            .into_iter()
            .map(|button| Press { button, kind })
            .collect()
    }

    /// Takes in one thing a controller did, and says which button that pressed, if it did.
    fn did(&mut self, event: gilrs::Event, now: Instant) -> Option<Button> {
        let pad = self.gilrs.gamepad(event.id);
        let of = Kind::of(pad.name(), pad.vendor_id());
        let east = east_accepts(of, self.wish.as_deref());
        match event.event {
            EventType::ButtonPressed(physical, _) => {
                let button = button(physical, east)?;
                self.kind = of;
                self.held.press(button, now);
                return Some(button);
            }
            EventType::ButtonReleased(physical, _) => {
                self.held.release(button(physical, east)?);
            }
            EventType::AxisChanged(axis, value, _) => {
                let (right, x, y) = match axis {
                    Axis::LeftStickX => (false, Some(value), None),
                    Axis::LeftStickY => (false, None, Some(value)),
                    Axis::RightStickX => (true, Some(value), None),
                    Axis::RightStickY => (true, None, Some(value)),
                    // A D-pad that reports as an axis comes as buttons already.
                    _ => return None,
                };
                let stick = self.sticks.entry((event.id, right)).or_default();
                let (let_go, taken) = stick.moved(x, y);
                if let Some(button) = let_go {
                    self.held.release(button);
                }
                let button = taken?;
                self.kind = of;
                self.held.press(button, now);
                return Some(button);
            }
            EventType::Connected => {
                // How its buttons are told apart says why, when they are taken wrong.
                let by = pad.mapping_source();
                log::info!("controller connected: {} ({of:?}, by {by:?})", pad.name());
            }
            EventType::Disconnected => {
                log::info!("controller gone: {}", pad.name());
                self.sticks.retain(|(id, _), _| *id != event.id);
                // Nothing it held goes on without it.
                self.held = Held::default();
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_is_a_key_and_has_a_name_of_its_own() {
        for button in Button::ALL {
            assert!(Keystroke::parse(button.key()).is_ok(), "{button:?}");
            assert_eq!(Button::named(button.name()), Some(button));
            for kind in [Kind::Xbox, Kind::PlayStation, Kind::Nintendo] {
                assert!(!kind.label(button).is_empty());
            }
        }
        assert_eq!(Button::named("turbo"), None);
    }

    #[gpui::test]
    fn what_buttons_do_is_said_in_the_words_of_the_controller_in_use(
        cx: &mut gpui::TestAppContext,
    ) {
        let says = [(Button::Accept, "open"), (Button::West, "watched")];
        cx.update(|cx| {
            assert_eq!(legend(&says, cx), None);
            cx.set_global(InUse(Kind::PlayStation));
            assert_eq!(legend(&says, cx).as_deref(), Some("✕ open   □ watched"));
            cx.set_global(InUse(Kind::Nintendo));
            assert_eq!(legend(&says, cx).as_deref(), Some("A open   Y watched"));
        });
    }

    #[test]
    fn a_window_takes_presses_in_front_and_before_it_was_ever_told_so() {
        let mut window = InFront::default();
        // No keyboard, no word from the window system: the controller is all there is.
        assert!(window.takes(false));
        assert!(window.takes(true));
        // Once it has been in front, behind is behind.
        assert!(!window.takes(false));
        assert!(window.takes(true));
    }

    #[test]
    fn a_controller_is_the_kind_it_reports_as() {
        assert_eq!(
            Kind::of("Wireless Controller", Some(0x054c)),
            Kind::PlayStation
        );
        assert_eq!(
            Kind::of("DualSense Wireless Controller", None),
            Kind::PlayStation
        );
        assert_eq!(Kind::of("Xbox Series X Controller", None), Kind::Xbox);
        assert_eq!(
            Kind::of("Nintendo Switch Pro Controller", None),
            Kind::Nintendo
        );
        // One with a switch for how it reports: as Nintendo's, as Xbox's, as itself.
        assert_eq!(Kind::of("Pro Controller", Some(0x057e)), Kind::Nintendo);
        assert_eq!(Kind::of("8BitDo Pro 2", Some(0x045e)), Kind::Xbox);
        assert_eq!(Kind::of("8BitDo Pro 2", Some(0x2dc8)), Kind::Xbox);
        assert_eq!(Kind::of("", None), Kind::Xbox);
    }

    #[test]
    fn the_lower_two_buttons_change_places_on_a_nintendo_controller() {
        use gilrs::Button as P;
        let on = |kind, wish| east_accepts(kind, wish);
        assert_eq!(button(P::South, on(Kind::Xbox, None)), Some(Button::Accept));
        assert_eq!(
            button(P::East, on(Kind::PlayStation, None)),
            Some(Button::Back)
        );
        assert_eq!(
            button(P::East, on(Kind::Nintendo, None)),
            Some(Button::Accept)
        );
        assert_eq!(
            button(P::South, on(Kind::Nintendo, None)),
            Some(Button::Back)
        );
        // Said from outside, for a controller taken for the wrong kind.
        assert_eq!(
            button(P::South, on(Kind::Nintendo, Some("south"))),
            Some(Button::Accept)
        );
        assert_eq!(
            button(P::East, on(Kind::Xbox, Some("east"))),
            Some(Button::Accept)
        );
        assert_eq!(button(P::LeftTrigger, false), Some(Button::LeftBumper));
        assert_eq!(button(P::RightTrigger2, false), Some(Button::RightTrigger));
        assert_eq!(button(P::Mode, false), None);
    }

    #[test]
    fn a_stick_is_a_way_once_pushed_far_and_until_it_comes_well_back() {
        let mut stick = Stick::default();
        assert_eq!(stick.moved(Some(0.5), None), (None, None));
        assert_eq!(stick.moved(Some(0.7), None), (None, Some(Button::Right)));
        // Back under what it took to count, and it still counts.
        assert_eq!(stick.moved(Some(0.5), None), (None, None));
        assert_eq!(stick.moved(Some(0.2), None), (Some(Button::Right), None));
        // Up is positive. Round to the other axis without letting go: one way for another.
        assert_eq!(stick.moved(None, Some(0.9)), (None, Some(Button::Up)));
        assert_eq!(
            stick.moved(Some(-1.), None),
            (Some(Button::Up), Some(Button::Left))
        );
        assert_eq!(
            stick.moved(Some(0.), Some(-1.)),
            (Some(Button::Left), Some(Button::Down))
        );
        assert_eq!(stick.moved(None, Some(0.)), (Some(Button::Down), None));
    }

    #[test]
    fn a_way_that_is_held_goes_again_after_a_while_and_then_often() {
        let start = Instant::now();
        let after = |millis| start + Duration::from_millis(millis);
        let mut held = Held::default();
        held.press(Button::Down, start);
        // Not a way to move: pressed once however long it is held.
        held.press(Button::Accept, start);
        assert_eq!(held.due(after(399)), []);
        assert_eq!(held.due(after(400)), [Button::Down]);
        assert_eq!(held.due(after(450)), []);
        assert_eq!(held.due(after(510)), [Button::Down]);
        // Late by several turns: once.
        assert_eq!(held.due(after(2000)), [Button::Down]);
        held.release(Button::Down);
        assert_eq!(held.due(after(4000)), []);
    }
}
