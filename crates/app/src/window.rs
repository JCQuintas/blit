use crate::size::sized;
use crate::theme;
use crate::{
    icons::{Icon, Icons},
    keys, pad,
    parts::{self, Edge, Fill, Mark},
    picture::{self, Picture, TRANSPARENT_WINDOW},
    seek_bar::{self, SeekBar, SeekTo},
    sound::{self, Sound},
    source::{Drawn, Located, Numbered, Opened, Previews, Quality, Source},
    tracks,
};
use domain::{ItemId, PlayerCapabilities, QueueId, QueueItem, Segment, SegmentKind};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, Context, DispatchPhase, Div, Entity, EventEmitter, FocusHandle, Keystroke,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, NavigationDirection, Pixels,
    ScrollDelta, ScrollEvent, ScrollHandle, Stateful, Subscription, Task, TitlebarOptions,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, canvas, div,
    point, prelude::*, px, rgb, rgba, size,
};
use platform::{
    now_playing::{NowPlaying, Pressed, Told},
    wake::KeepAwake,
};
use player::{
    Advance, CommandSource, Instant, LocalAuthority, PlaybackAuthority, PlaybackCommand,
    PlaybackSession, PlaybackState, Player as _, PlayerEvent, RepeatMode, SessionEvent, Status,
    TrackId, TrackKind,
    reporting::{Report, ReportSchedule},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

/// How far the arrow keys go.
const STEP: Duration = Duration::from_secs(10);
/// How many key presses it takes from silent to full volume.
const VOLUME_STEPS: f32 = 20.;
/// How long the line is that the volume is dragged along, in pixels before the display's
/// scale.
const VOLUME_WIDTH: f32 = 80.;
/// How fast it can play, 1 being as it was made.
const SPEEDS: [f64; 7] = [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.];
/// How long what a key just did stays said on the picture.
const SAID_FOR: Duration = Duration::from_millis(1200);
/// How far a trackpad is stroked for one of those steps, in the same pixels. A wheel says
/// its notches itself.
const WHEEL_STEP: f32 = 24.;
/// How much of the window's bottom the controls take with the space under them and a little
/// above, in pixels before the display's scale: the seek bar's row and the buttons' under it.
const CONTROLS_HEIGHT: f32 = 108.;
/// How far in from the window's edges the player's own things are.
const EDGE: f32 = 24.;
/// How wide an open list is, how far it keeps from the window's edges, and how high it
/// has to be able to get to stand over the controls: lower, it covers them.
const LIST: f32 = 340.;
const LIST_EDGE: f32 = 16.;
const LIST_ROOM: f32 = 200.;
/// How big a button of the controls is to hit, and the one that pauses.
const SIGN: f32 = 44.;
/// How far apart the bar's buttons are for a finger.
const BAR_GAP: f32 = 8.;
const SIGN_PAUSE: f32 = 52.;
/// How wide the window is while it is small and above the others, in the same pixels.
const MINI_WIDTH: f32 = 400.;
/// How small the window may be made, wide and high.
const SMALLEST: (f32, f32) = (320., 180.);
/// A window narrower than this, in the same pixels, has no room for every button of the
/// control bar and a seek bar worth aiming at.
const NARROW: f32 = 560.;
/// A stretch is not offered for skipping this close to its end: a skip lands there give or
/// take a frame, and is not to be offered again.
const SKIP_MARGIN: Duration = Duration::from_millis(500);
/// What follows is offered this long before the end of what plays.
const NEXT_UP: Duration = Duration::from_secs(10);
/// How long the controls stay after the last sign of life from the user.
const HIDE_AFTER: Duration = Duration::from_secs(3);

/// A scripted run: play for a while without sound, print what happened, and exit with 0 only
/// if frames were drawn and the position moved.
#[derive(Debug, PartialEq)]
pub struct Check {
    pub after: Duration,
    /// Where to save a picture of the window just before the end.
    pub shot: Option<PathBuf>,
    /// What is done halfway through, in this order.
    pub steps: Vec<Step>,
    /// Whether the window is drawn anew for every frame of the display from halfway on, and
    /// how far apart those came is said at the end. For measuring (plan §6.7).
    pub frames: bool,
}

/// One thing a scripted run does.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Presses a key, as if typed.
    Key(Keystroke),
    /// Lets time pass before the next step. Written `wait:<seconds>` among the keys.
    Wait(Duration),
    /// Types text, one key a character. Written `type:<text>`; the text has no spaces in it.
    Type(String),
    /// Closes the window, as its close button does: on a Mac by asking the system to, which
    /// is another way through GPUI than removing it. Written `close`. The program then ends
    /// the way it does for a user, without a verdict.
    Close,
    /// Quits the program with the window still open, as the system's Quit does. Written
    /// `quit`.
    Quit,
    /// Moves the pointer to a place in the window, no button held. Written `point:<x>,<y>`,
    /// from the left and from the top; a negative number counts from the far edge.
    Point(f32, f32),
    /// Presses a button of a controller, by the way a real one's presses come in. Written
    /// `pad:<button>`, with the names of `pad::Button::name`.
    Pad(pad::Button),
    /// Clicks at a place in the window, counted as `point:` counts. Written
    /// `click:<x>,<y>`.
    Click(f32, f32),
    /// Holds a file over the middle of the window, as one dragged there from another
    /// program is. Written `hold:<path>`; the path has no spaces in it.
    Hold(PathBuf),
    /// The same, and lets go of it there. Written `drop:<path>`.
    Drop(PathBuf),
}

/// Presses the pointer's first button at a place in the window and lets go of it there. A
/// negative number counts from the right or from the bottom.
fn click(x: f32, y: f32, window: &mut Window, cx: &mut App) {
    let size = window.viewport_size();
    let along = |at: f32, length: gpui::Pixels| if at < 0. { length + px(at) } else { px(at) };
    let position = point(along(x, size.width), along(y, size.height));
    let down = MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    window.dispatch_event(gpui::PlatformInput::MouseDown(down), cx);
    let up = gpui::MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
    };
    window.dispatch_event(gpui::PlatformInput::MouseUp(up), cx);
}

/// Holds a file over the middle of the window, by the way the system says that one dragged
/// from another program came, and lets go of it there if `dropped`.
fn hold(path: PathBuf, dropped: bool, window: &mut Window, cx: &mut App) {
    let size = window.viewport_size();
    let position = point(size.width / 2., size.height / 2.);
    let came = gpui::FileDropEvent::Entered {
        position,
        paths: gpui::ExternalPaths(vec![path].into()),
    };
    window.dispatch_event(gpui::PlatformInput::FileDrop(came), cx);
    if dropped {
        let let_go = gpui::FileDropEvent::Submit { position };
        window.dispatch_event(gpui::PlatformInput::FileDrop(let_go), cx);
    }
}

/// Has the system close the window as its own close button does, where there is a way to
/// ask that: a window the system closes goes another way through GPUI than one the program
/// removes. Says whether it was asked.
fn press_close(cx: &mut gpui::AsyncWindowContext) -> bool {
    #[cfg(all(target_os = "macos", not(test)))]
    if let Ok(Ok(ns_window)) = cx.update(|window, _| crate::shot::ns_window(window)) {
        let nobody = std::ptr::null_mut::<objc2::runtime::AnyObject>();
        // Not while the window is being updated: it asks back whether it may close.
        // SAFETY: the live `NSWindow`, nothing having run since it was asked for;
        // `performClose:` takes whoever asks, or nobody, and returns nothing.
        let _: () = unsafe { objc2::msg_send![ns_window, performClose: nobody] };
        return true;
    }
    let _ = cx;
    false
}

/// Notes when each frame of the display comes, and has the whole window drawn anew for it.
fn time_frames(window: &Window, times: Rc<RefCell<Vec<Instant>>>) {
    window.on_next_frame(move |window, _| {
        times.borrow_mut().push(Instant::now());
        window.refresh();
        time_frames(window, times);
    });
}

/// How far apart frames came: how many times that was measured, the usual time between two
/// (the one in the middle), the longest, and how often it took half as long again as usual
/// or more, which is a frame of the display missed.
fn paced(times: &[Instant]) -> Option<String> {
    let mut apart: Vec<Duration> = times.windows(2).map(|two| two[1] - two[0]).collect();
    apart.sort_unstable();
    let usual = *apart.get(apart.len() / 2)?;
    let longest = *apart.last()?;
    let late = apart.iter().filter(|time| **time * 2 >= usual * 3).count();
    let ms = |time: Duration| time.as_secs_f64() * 1000.;
    Some(format!(
        "drawn={} usual={:.2}ms longest={:.2}ms late={late}",
        apart.len(),
        ms(usual),
        ms(longest)
    ))
}

/// The two numbers of a `point:` step.
fn place(text: &str) -> Option<(f32, f32)> {
    let (x, y) = text.split_once(',')?;
    let number = |text: &str| text.parse::<f32>().ok().filter(|number| number.is_finite());
    Some((number(x)?, number(y)?))
}

impl Check {
    /// Takes `--check <seconds>`, `--shot <png>`, `--keys "<keys>"` and `--frames` out of a
    /// program's arguments, so each program only parses its own.
    pub fn take(args: &mut Vec<String>) -> Result<Option<Self>, String> {
        let mut value_of = |option: &str, what: &str| -> Result<Option<String>, String> {
            let Some(at) = args.iter().position(|arg| arg == option) else {
                return Ok(None);
            };
            if at + 1 >= args.len() {
                return Err(format!("{option} needs {what}"));
            }
            args.remove(at);
            Ok(Some(args.remove(at)))
        };
        let seconds = value_of("--check", "a number of seconds")?;
        let shot = value_of("--shot", "a file name")?.map(PathBuf::from);
        let keys = value_of("--keys", "keys to press, such as \"space right\"")?;
        let frames = args.iter().position(|arg| arg == "--frames");
        let frames = frames.map(|at| args.remove(at)).is_some();
        let Some(seconds) = seconds else {
            return if shot.is_some() || keys.is_some() || frames {
                Err("--shot, --keys and --frames need --check".to_owned())
            } else {
                Ok(None)
            };
        };
        // GPUI parses keys from text that lives as long as the program; this one is given once.
        let keys: &'static str = keys.unwrap_or_default().leak();
        let steps = keys
            .split_whitespace()
            .map(|step| match (step, step.strip_prefix("wait:")) {
                ("close", _) => Ok(Step::Close),
                _ if step.starts_with("type:") => Ok(Step::Type(step["type:".len()..].to_owned())),
                ("quit", _) => Ok(Step::Quit),
                _ if step.starts_with("point:") => place(&step["point:".len()..])
                    .map(|(x, y)| Step::Point(x, y))
                    .ok_or_else(|| format!("--keys: {step:?} needs two numbers, as point:300,-26")),
                _ if step.starts_with("click:") => place(&step["click:".len()..])
                    .map(|(x, y)| Step::Click(x, y))
                    .ok_or_else(|| format!("--keys: {step:?} needs two numbers, as click:300,200")),
                _ if step.starts_with("hold:") => Ok(Step::Hold(step["hold:".len()..].into())),
                _ if step.starts_with("drop:") => Ok(Step::Drop(step["drop:".len()..].into())),
                _ if step.starts_with("pad:") => pad::Button::named(&step["pad:".len()..])
                    .map(Step::Pad)
                    .ok_or_else(|| format!("--keys: {step:?} names no button of a controller")),
                (_, Some(seconds)) => seconds
                    .parse::<f64>()
                    .ok()
                    .filter(|seconds| seconds.is_finite() && *seconds >= 0.)
                    .map(|seconds| Step::Wait(Duration::from_secs_f64(seconds)))
                    .ok_or_else(|| format!("--keys: {step:?} needs a number of seconds")),
                (_, None) => Keystroke::parse(step)
                    .map(Step::Key)
                    .map_err(|error| format!("--keys: {error}")),
            })
            .collect::<Result<_, _>>()?;
        let seconds = seconds
            .parse::<f64>()
            .ok()
            .filter(|seconds| seconds.is_finite() && *seconds > 0.);
        let after = Duration::from_secs_f64(seconds.ok_or("--check needs a number of seconds")?);
        Ok(Some(Self {
            after,
            shot,
            steps,
            frames,
        }))
    }

    /// Runs the script in `window`: goes through the steps from halfway on and, when the time
    /// is up (waits among the steps come out of the second half), takes the picture, asks `verdict` what happened, and ends the program: with 0 if
    /// `verdict` says the run passed. `verdict` also has to shut down what must not be cut
    /// off, since nothing runs after it.
    pub fn start(
        self,
        window: &Window,
        cx: &App,
        verdict: impl FnOnce(&mut Window, &mut App) -> bool + 'static,
    ) {
        // Said when the window was first drawn, for whoever measures how long that took:
        // the first frame of the display comes before the drawing, the second after it.
        window.on_next_frame(|window, _| {
            window.on_next_frame(|_, _| println!("check: first frame"));
        });
        window
            .spawn(cx, async move |cx| {
                let half = self.after / 2;
                cx.background_executor().timer(half).await;
                let times = Rc::new(RefCell::new(Vec::new()));
                if self.frames {
                    cx.update(|window, _| time_frames(window, Rc::clone(&times)))
                        .ok();
                }
                let mut left = self.after - half;
                for step in self.steps {
                    match step {
                        Step::Key(key) => {
                            cx.update(|window, cx| window.dispatch_keystroke(key, cx))
                                .ok();
                        }
                        Step::Wait(time) => {
                            cx.background_executor().timer(time).await;
                            left = left.saturating_sub(time);
                        }
                        Step::Type(text) => {
                            for character in text.chars() {
                                let key = Keystroke {
                                    modifiers: gpui::Modifiers::default(),
                                    key: character.to_string(),
                                    key_char: Some(character.to_string()),
                                };
                                cx.update(|window, cx| window.dispatch_keystroke(key, cx))
                                    .ok();
                            }
                        }
                        Step::Pad(button) => {
                            let press = pad::Press {
                                button,
                                kind: pad::Kind::default(),
                            };
                            cx.update(|window, cx| pad::press(press, window, cx)).ok();
                        }
                        Step::Click(x, y) => {
                            cx.update(|window, cx| click(x, y, window, cx)).ok();
                        }
                        Step::Hold(path) => {
                            cx.update(|window, cx| hold(path, false, window, cx)).ok();
                        }
                        Step::Drop(path) => {
                            cx.update(|window, cx| hold(path, true, window, cx)).ok();
                        }
                        Step::Close => {
                            if !press_close(cx) {
                                cx.update(|window, _| window.remove_window()).ok();
                            }
                        }
                        Step::Quit => {
                            cx.update(|_, cx| cx.quit()).ok();
                        }
                        Step::Point(x, y) => {
                            cx.update(|window, cx| {
                                let size = window.viewport_size();
                                let along = |at: f32, length: gpui::Pixels| {
                                    if at < 0. { length + px(at) } else { px(at) }
                                };
                                let moved = gpui::MouseMoveEvent {
                                    position: point(along(x, size.width), along(y, size.height)),
                                    pressed_button: None,
                                    modifiers: gpui::Modifiers::default(),
                                };
                                window.dispatch_event(gpui::PlatformInput::MouseMove(moved), cx);
                            })
                            .ok();
                        }
                    }
                }
                cx.background_executor().timer(left).await;
                let passed = cx.update(|window, cx| {
                    if let Some(shot) = &self.shot {
                        match crate::shot::screenshot(window, shot) {
                            Ok(()) => println!("check: window saved to {}", shot.display()),
                            Err(problem) => println!("check: no picture of the window: {problem}"),
                        }
                    }
                    if let Some(pace) = paced(&times.borrow()) {
                        println!("check: {pace}");
                    }
                    // How big the window ended up, and whether above the others, which the
                    // window itself is asked.
                    let size = window.viewport_size();
                    println!(
                        "check: window {:.0} by {:.0}{}",
                        f32::from(size.width),
                        f32::from(size.height),
                        if crate::on_top::kept(window) {
                            ", above the others"
                        } else {
                            ""
                        }
                    );
                    verdict(window, cx)
                });
                std::process::exit(if passed.unwrap_or(false) { 0 } else { 1 });
            })
            .detach();
    }
}

/// A list that opens above the control bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Menu {
    /// Audio tracks, or subtitles.
    Tracks(TrackKind),
    /// How subtitles look, from the options' row for it.
    Look,
    /// What else there is to set about what plays, a row to each thing.
    Quality,
    /// The qualities to pick from, from the options' row for them.
    Qualities,
    /// How fast it plays, from the options' row for it.
    Speeds,
    /// What there is to do about the group watched with ([`Company`]).
    Company,
}

impl Menu {
    /// What the list is of, said above its rows, and on the row that leads to it.
    fn title(self) -> &'static str {
        match self {
            Self::Tracks(TrackKind::Audio) => "Audio",
            Self::Tracks(_) => "Subtitles",
            Self::Look => "Subtitle appearance",
            Self::Quality => "Options",
            Self::Qualities => "Quality",
            Self::Speeds => "Speed",
            Self::Company => "Watching together",
        }
    }

    /// The list this one is got to from, and gone back to. The one about the group has
    /// a key and a sign of its own, and closes.
    fn from(self) -> Option<Self> {
        match self {
            Self::Look | Self::Qualities | Self::Speeds => Some(Self::Quality),
            Self::Tracks(_) | Self::Quality | Self::Company => None,
        }
    }
}

/// A button of the bar along the bottom, in the order they stand there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum BarButton {
    Previous,
    Rewind,
    Pause,
    Forward,
    Next,
    Mute,
    Subtitles,
    Audio,
    Options,
    Turn,
    Fullscreen,
}

impl BarButton {
    /// What a test finds it by, and a run names it by.
    fn name(self) -> &'static str {
        match self {
            Self::Previous => "previous",
            Self::Rewind => "rewind",
            Self::Pause => "pause",
            Self::Forward => "forward",
            Self::Next => "next",
            Self::Mute => "mute",
            Self::Subtitles => "subtitles",
            Self::Audio => "audio",
            Self::Options => "quality",
            Self::Turn => "turn",
            Self::Fullscreen => "fullscreen",
        }
    }

    /// The list it opens, if it opens one.
    fn list(self) -> Option<Menu> {
        match self {
            Self::Subtitles => Some(Menu::Tracks(TrackKind::Subtitle)),
            Self::Audio => Some(Menu::Tracks(TrackKind::Audio)),
            Self::Options => Some(Menu::Quality),
            _ => None,
        }
    }
}

/// What a button that is only a picture is for, and its key: shown by the pointer that
/// rests on it. The last says whether the button is in the bar along the bottom.
struct Tip(&'static str, &'static str, bool);

/// How much nothing hangs under the name of a button of the bar. GPUI puts what it shows at
/// the pointer, to its lower right, and over it only where the window ends: with this much
/// more to it, it ends there from anywhere in the bar, and the name stands clear over the
/// bar, not on the buttons beside.
const TIP_LIFT: f32 = 56.;

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = div()
            .px(sized(10.))
            .py(sized(6.))
            .flex()
            .items_center()
            .gap(sized(8.))
            .rounded(sized(8.))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::LINE))
            .text_size(sized(13.))
            // Drawn outside everything else in the window: it says its typeface itself.
            .font_family(theme::FONT)
            .text_color(rgb(theme::TEXT))
            .child(self.0)
            // The key where there are keys: a finger's touch brings the name too.
            .when(platform::keyboard() && !self.1.is_empty(), |name| {
                name.child(crate::legend::cap(self.1))
            });
        div()
            .when(self.2, |tip| tip.pb(sized(TIP_LIFT)))
            .child(name)
    }
}

/// What a row of an open list does when it is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuPick {
    /// A track, or no subtitles.
    Track(TrackKind, Option<TrackId>),
    /// A quality, by its place among the source's.
    Quality(usize),
    /// The audio the source is to deliver with, by its place among what it offers.
    Audio(usize),
    /// Subtitles the source is to draw into the picture, by their place among those.
    Drawn(usize),
    /// Surround sound handed on undecoded, or no longer.
    Passthrough,
    /// The window small and above the others, or as it was.
    Mini,
    /// Subtitles at this step of their own.
    SubtitleSize(usize),
    /// Or as big as everything else again.
    SubtitleSizeFollows,
    /// The next colour for subtitles, the next thing around their letters, the next thing
    /// behind them (`crate::subtitles`).
    SubtitleLook(crate::subtitles::Part),
    /// As fast as this one of [`SPEEDS`].
    Speed(usize),
    /// What the keys do, said on the screen from here on, or no longer.
    Keys,
    /// On to another list: all a thing can be, or what there is to do about the group.
    Open(Menu),
    /// Nothing: the group is stayed in, and the list about it closes.
    Stay,
    /// The group is left ([`GroupWish::Leave`]).
    LeaveGroup,
    /// What the group plays through in an order somebody drew, or in its own again.
    GroupShuffle,
    /// How the group goes on at the end: the next way of the three.
    GroupRepeat,
}

/// A row of an open list.
struct MenuEntry {
    /// For telling the rows apart, and for a test to find one.
    key: usize,
    selector: String,
    name: String,
    /// What tells it from another by that name, said small under it.
    detail: Option<String>,
    /// It is what is on now.
    on: bool,
    /// What it stands at, said at the row's end, where it is no one thing to pick.
    stands: Option<String>,
    pick: MenuPick,
}

impl MenuEntry {
    /// A row with a name and what it does, and nothing more said of it.
    fn new(
        key: usize,
        selector: impl Into<String>,
        name: impl Into<String>,
        pick: MenuPick,
    ) -> Self {
        Self {
            key,
            selector: selector.into(),
            name: name.into(),
            detail: None,
            on: false,
            stands: None,
            pick,
        }
    }

    /// A row of steps to pick from, not one thing to pick.
    fn is_steps(&self) -> bool {
        matches!(self.pick, MenuPick::SubtitleSize(_))
    }
}

/// How a [`PlayerView`] is to behave.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerOptions {
    /// A scripted run: no sound, and the controls stay up for its picture of the window.
    pub scripted: bool,
    /// There is somewhere to go back to. A back button is shown and escape goes back; either
    /// is said with a [`Back`] event, and the view goes on playing until it is dropped.
    pub can_go_back: bool,
    /// Plays nothing by itself: what to play is said from outside, as a group that watches
    /// together says it ([`PlayerView::play_as_told`]).
    pub told_what: bool,
}

/// The group that watches what plays, where one does: said beside the name of what plays,
/// with a list of what there is to do about it ([`PlayerView::set_company`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Company {
    /// What the group is called.
    pub name: String,
    /// Who else is in it, in words: "With ada and bo".
    pub with: String,
    /// How many are in it, the user too.
    pub members: usize,
    /// While it plays something: whether in an order that was drawn, and how it goes on
    /// at the end. Both are offered to change then.
    pub order: Option<(bool, RepeatMode)>,
}

/// What the user wants about the group they watch with. The view does none of it: whoever
/// holds it does, and says what came of it ([`PlayerView::set_company`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupWish {
    /// To leave it. What plays is left alone.
    Leave,
    /// What it plays through in an order that is drawn, or in its own.
    Shuffle(bool),
    Repeat(RepeatMode),
}

impl EventEmitter<GroupWish> for PlayerView {}

/// The user wants to leave the player.
pub struct Back;

/// Playback ended by itself: the last thing to play played to its end, or it was stopped.
pub struct Finished;

impl EventEmitter<Finished> for PlayerView {}

/// What can be asked of a player from outside its window: by another client, later by the
/// keyboard's media keys.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Command(PlaybackCommand),
    /// A track by the number the source counts it by ([`Source::numbered`]), which is how
    /// another client names it; `None` for no subtitles.
    Track(TrackKind, Option<i32>),
    /// One step louder, as the up arrow.
    VolumeUp,
    VolumeDown,
    ToggleMute,
    /// A step back in what plays, as the left arrow, or on.
    StepBack,
    StepForward,
}

impl EventEmitter<Back> for PlayerView {}

/// The player as a view: the picture, the controls over it, and the playback behind them.
/// Dropping it ends playback.
pub struct PlayerView {
    /// `None` when starting failed (`problem` says why) and once playback is shut down.
    session: Option<PlaybackSession>,
    /// Where what is played comes from.
    source: Box<dyn Source>,
    /// What the player says it can take; the source is told this.
    capabilities: PlayerCapabilities,
    title: String,
    /// What the source said about how the current item is delivered.
    /// What the source said about how each item is delivered.
    notes: HashMap<QueueId, String>,
    /// The small pictures the source has of each item it located with some.
    previews: HashMap<QueueId, Previews>,
    /// The intro, the credits and the like that the source knows of in each item.
    segments: HashMap<QueueId, Vec<Segment>>,
    /// Those of them that were skipped unasked, by where they start.
    skipped: HashSet<(QueueId, Duration)>,
    /// Something has been playing, so that going idle means it ended.
    started: bool,
    /// Held while something plays and is not paused: nobody touches the keyboard then, and
    /// the display must stay on all the same.
    awake: Option<KeepAwake>,
    /// This program among what plays on the system, with the system's keys for it, and the
    /// ear for those.
    system: Option<(NowPlaying, Task<()>)>,
    /// When the source is due to hear about playback.
    reports: ReportSchedule,
    /// Which item each queue entry the session asked about is, for the reports.
    items: HashMap<QueueId, ItemId>,
    problem: Option<String>,
    seek_bar: Entity<SeekBar>,
    /// What the keys go to.
    focus: FocusHandle,
    /// Nothing was pressed or moved for a while. The controls are out of the way then, as long
    /// as something plays.
    idle: bool,
    /// Counts down to `idle`.
    hide: Option<Task<()>>,
    /// The pointer was put out of sight with the controls, and has not moved since.
    pointer_away: bool,
    /// The pointer is on the control bar, moving or not: what somebody is about to press
    /// is not taken away from under the pointer.
    on_bar: bool,
    /// The button of the bar the keys are on, while they are on the bar and not on the
    /// picture (docs/decisions/0081): for a remote control, which has arrows and no key
    /// for a list.
    bar_at: Option<BarButton>,
    /// As of the last render: the window has room for all of the bar.
    wide: bool,
    /// And how wide it is, in points.
    across: f32,
    /// The pointer is on the picture.
    on_picture: bool,
    /// The volume to come back to from silence: the last one that was above nothing.
    loud: f32,
    /// The pointer is held down on the volume's line.
    volume_drag: bool,
    /// How much of a step of the volume a trackpad has been stroked and not yet counted.
    wheel: f32,
    /// What a key just did, said on the picture for a moment: how loud, how fast.
    said: Option<String>,
    /// Counts down to that going away.
    unsay: Option<Task<()>>,
    /// The moment something was put off until by whoever says what playback does, and the
    /// wait for it.
    due: Option<(Instant, Task<()>)>,
    /// The group that watches along, where one does.
    company: Option<Company>,
    /// The list that is open, if one is.
    menu: Option<Menu>,
    /// The row of it the keys are on.
    menu_row: usize,
    /// Where a list longer than the window has room for is scrolled to.
    menu_scroll: ScrollHandle,
    /// Surround sound is to be handed to the audio device undecoded, where that can be.
    passthrough: bool,
    /// While the window is small and above the others: the size it had before.
    mini: Option<gpui::Size<gpui::Pixels>>,
    /// Whether the window can be put above the others here.
    can_mini: bool,
    /// The window fills the screen, as of when it was last drawn.
    fullscreen: bool,
    /// The screen was turned on its side from here (`platform::turn`), and is given back
    /// when this ends.
    turned: bool,
    /// Where an item is to go on from once it has been located again, as after a change of
    /// quality.
    go_on_from: Option<(QueueId, Duration)>,
    /// Which asking of the source for an item was the last: an answer to an earlier one is
    /// out of date.
    located: HashMap<QueueId, u64>,
    /// What the player was last told about how much of the picture's bottom the controls
    /// cover, to tell it only when that changes.
    covered: f32,
    /// The sizes picked, as the player was last told the subtitles' (docs/decisions/0058).
    sizes: crate::size::Sizes,
    /// How subtitles look, as the player was last told.
    look: player::SubtitleLook,
    options: PlayerOptions,
    _seeks: Subscription,
    /// Where the picture goes in this window. Declared after `session` so the player, which
    /// stops the drawing, goes first.
    picture: Option<Picture>,
}

impl PlayerView {
    /// Starts playing what `source` gives, in `window`.
    pub fn new(
        source: Box<dyn Source>,
        options: PlayerOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::without_player(source, options, window, cx);
        // A scripted run makes no sound.
        match this.start_player(options.scripted, window, cx) {
            Ok(()) if options.told_what => {}
            Ok(()) => this.open(cx),
            Err(problem) => this.problem = Some(problem),
        }
        this
    }

    /// Hands what playback does to somebody else: to a group that watches together, or
    /// back to whoever sits here.
    pub fn set_authority(&mut self, authority: Box<dyn PlaybackAuthority>) {
        if let Some(session) = &mut self.session {
            session.set_authority(authority);
        }
    }

    /// Says which group watches along, or that none does any more: a sign beside the
    /// name of what plays, which opens the list of what there is to do about the group.
    pub fn set_company(&mut self, company: Option<Company>, cx: &mut Context<Self>) {
        if company.is_none() && self.menu == Some(Menu::Company) {
            self.menu = None;
        }
        self.company = company;
        // An open list about it may have fewer rows now.
        if self.menu == Some(Menu::Company) {
            let last = self.menu_entries(Menu::Company).len().saturating_sub(1);
            self.menu_row = self.menu_row.min(last);
        }
        cx.notify();
    }

    /// Plays what somebody else says is played, as a group that watches together does
    /// (docs/decisions/0071): `items`, beginning with the one at `start`, from `from` in
    /// it. Where that one plays already it plays on, with `items` around it, unless it is
    /// to start `anew`, as what a group repeats does. Where the items are the ones there
    /// were, what was picked for the last of them holds for this one.
    pub fn play_as_told(
        &mut self,
        items: Vec<QueueItem>,
        start: usize,
        from: Duration,
        anew: bool,
        cx: &mut Context<Self>,
    ) {
        let (Some(session), Some(first)) = (&self.session, items.get(start)) else {
            return;
        };
        let entry = first.queue_id;
        let state = session.state();
        let ids = |items: &[QueueItem]| -> Vec<QueueId> {
            items.iter().map(|item| item.queue_id).collect()
        };
        let same = ids(session.queue().items()) == ids(&items);
        if state.current == Some(entry) && state.status != Status::Idle && !anew {
            if !same {
                let around = PlaybackCommand::Requeue { items };
                self.dispatch(around, CommandSource::SyncPlay, cx);
            }
            return;
        }
        self.go_on_from = Some((entry, from));
        let command = if same {
            PlaybackCommand::PlayItem(entry)
        } else {
            PlaybackCommand::SetQueue { items, start }
        };
        self.dispatch(command, CommandSource::SyncPlay, cx);
    }

    /// The window with nothing to play with yet.
    fn without_player(
        source: Box<dyn Source>,
        options: PlayerOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let seek_bar = cx.new(|_| SeekBar::new());
        let seeks = cx.subscribe(&seek_bar, |this, _, SeekTo(target), cx| {
            this.press(PlaybackCommand::Seek(*target), cx);
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut this = Self {
            session: None,
            title: source.waiting(),
            passthrough: source.passthrough(),
            source,
            capabilities: PlayerCapabilities::default(),
            notes: HashMap::new(),
            previews: HashMap::new(),
            segments: HashMap::new(),
            skipped: HashSet::new(),
            started: false,
            awake: None,
            system: None,
            reports: ReportSchedule::new(),
            items: HashMap::new(),
            problem: None,
            seek_bar,
            focus,
            idle: false,
            hide: None,
            pointer_away: false,
            on_bar: false,
            bar_at: None,
            wide: true,
            across: 0.,
            on_picture: false,
            loud: 1.,
            volume_drag: false,
            wheel: 0.,
            said: None,
            unsay: None,
            due: None,
            company: None,
            menu: None,
            menu_row: 0,
            menu_scroll: ScrollHandle::new(),
            mini: None,
            can_mini: crate::on_top::ALLOWED,
            fullscreen: false,
            turned: false,
            go_on_from: None,
            located: HashMap::new(),
            covered: 0.,
            sizes: crate::size::picked(cx),
            look: crate::subtitles::picked(cx),
            options,
            _seeks: seeks,
            picture: None,
        };
        this.wake(cx);
        this
    }

    /// The window around a player that is not mpv, with no picture.
    #[cfg(test)]
    fn with_player(
        player: Box<dyn player::Player>,
        source: Box<dyn Source>,
        options: PlayerOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::without_player(source, options, window, cx);
        this.hold(player, cx);
        if !options.told_what {
            this.open(cx);
        }
        this
    }

    fn start_player(
        &mut self,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        // The player speaks on its own thread; this carries what it says to the UI thread.
        let (sender, mut events) = mpsc::unbounded();
        let forward = move |event| {
            let _ = sender.unbounded_send(event);
        };
        // A scripted run opens no audio device at all: no sound, and none needed.
        let mut player = picture::engine(silent, forward).map_err(|error| error.to_string())?;
        self.capabilities = player.capabilities();

        // Without a picture there is still sound, so this is said and playback goes on.
        match Picture::attach(&mut player, window, cx) {
            Ok(picture) => self.picture = Some(picture),
            Err(problem) => self.problem = Some(problem),
        }

        self.hold(Box::new(player), cx);
        // A scripted run leaves the system's list of what plays alone, unless it is asked
        // to: the machine it runs on may be playing somebody's music.
        if !silent || std::env::var("BLIT_MEDIA_CONTROLS").is_ok_and(|asked| asked == "1") {
            self.list_on_the_system(window, cx);
        }
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |this, cx| this.on_player_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Ok(())
    }

    /// The session around a player, which is told what was chosen about its sound.
    fn hold(&mut self, player: Box<dyn player::Player>, cx: &App) {
        let mut session = PlaybackSession::new(player, Box::new(LocalAuthority));
        if self.passthrough {
            session.set_passthrough(true);
        }
        session.set_waits(!self.source.goes_on());
        if self.sizes.subtitle_scale() != 1. {
            session.set_subtitle_scale(self.sizes.subtitle_scale());
        }
        // Always: what a player takes by itself is not the same from one to the next.
        self.look = crate::subtitles::picked(cx);
        session.set_subtitle_look(self.look);
        self.session = Some(session);
        self.take_sound(cx);
    }

    /// Takes the sound that is picked now, and tells the player where it is another than
    /// it has: what was picked the last time something played, here or in an earlier run
    /// (docs/decisions/0062). Not in a scripted run, which makes no sound and is to find
    /// things as they always are.
    fn take_sound(&mut self, cx: &App) {
        if self.options.scripted {
            return;
        }
        let picked = sound::picked(cx);
        let Some(session) = &mut self.session else {
            return;
        };
        let (volume, muted) = (session.state().volume, session.state().muted);
        if volume != picked.volume {
            let louder = PlaybackCommand::SetVolume(picked.volume);
            session.dispatch(louder, CommandSource::LocalUi, Instant::now());
            if picked.volume > 0. {
                self.loud = picked.volume;
            }
        }
        if muted != picked.muted {
            let muted = PlaybackCommand::SetMuted(picked.muted);
            session.dispatch(muted, CommandSource::LocalUi, Instant::now());
        }
    }

    /// Takes the sizes that are picked now, and tells the player the subtitles' if it is
    /// another than it knows; and how they look likewise.
    fn take_sizes(&mut self, cx: &App) {
        let sizes = crate::size::picked(cx);
        if sizes.subtitle_scale() != self.sizes.subtitle_scale()
            && let Some(session) = &mut self.session
        {
            session.set_subtitle_scale(sizes.subtitle_scale());
        }
        self.sizes = sizes;
        let look = crate::subtitles::picked(cx);
        if look != self.look
            && let Some(session) = &mut self.session
        {
            session.set_subtitle_look(look);
        }
        self.look = look;
    }

    /// The next of one part of how subtitles look (their colour, their edge and the
    /// rest), or the one before. The open list stays: what was picked shows under the
    /// eyes, and the next press goes on.
    fn look_step(&mut self, part: crate::subtitles::Part, forward: bool, cx: &mut Context<Self>) {
        let mut look = crate::subtitles::picked(cx);
        part.step(&mut look, forward);
        crate::subtitles::pick(look, cx);
        self.take_sizes(cx);
        self.wake(cx);
        cx.notify();
    }

    /// Subtitles at a step of their own, or at the screen's again for `None`. The open
    /// list stays, on its row of steps: what was picked shows under the eyes.
    fn size_subtitles(&mut self, step: Option<usize>, cx: &mut Context<Self>) {
        crate::size::pick_subtitles(step, cx);
        self.take_sizes(cx);
        if let Some(menu) = self.menu {
            let rows = self.menu_entries(menu);
            let steps = rows.iter().position(MenuEntry::is_steps);
            self.menu_row = steps.unwrap_or(0);
            self.menu_scroll.scroll_to_item(self.menu_row);
        }
        self.wake(cx);
        cx.notify();
    }

    /// What the row of the open list that the keys are on does.
    fn on_row(&self) -> Option<MenuPick> {
        let rows = self.menu.map(|menu| self.menu_entries(menu));
        let row = rows.as_ref().and_then(|rows| rows.get(self.menu_row));
        row.map(|row| row.pick)
    }

    /// Whether the open list is on a row of steps, where left and right pick.
    fn on_steps(&self) -> bool {
        matches!(self.on_row(), Some(MenuPick::SubtitleSize(_)))
    }

    /// Or on the one that says how fast it plays, where they pick too.
    fn on_speed(&self) -> bool {
        self.on_row() == Some(MenuPick::Open(Menu::Speeds))
    }

    /// One step smaller or bigger, slower or faster, where the open list is on such a row.
    fn menu_step(&mut self, up: bool, cx: &mut Context<Self>) {
        match self.on_row() {
            Some(MenuPick::SubtitleSize(_)) => {
                let step = crate::size::beside(self.sizes.subtitles(), up);
                self.size_subtitles(Some(step), cx);
            }
            Some(MenuPick::Open(Menu::Speeds)) => self.speed_step(up, cx),
            Some(MenuPick::SubtitleLook(part)) => self.look_step(part, up, cx),
            _ => {}
        }
    }

    /// Which of [`SPEEDS`] it plays at: the nearest, if something else set another.
    fn speed(&self) -> usize {
        let rate = self
            .session
            .as_ref()
            .map_or(1., |session| session.state().rate);
        let nearest = (0..SPEEDS.len()).min_by(|a, b| {
            let (a, b) = ((SPEEDS[*a] - rate).abs(), (SPEEDS[*b] - rate).abs());
            a.total_cmp(&b)
        });
        nearest.unwrap_or_default()
    }

    /// Plays as fast as the one of [`SPEEDS`] at `index`, and says so on the picture.
    fn set_speed(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(rate) = SPEEDS.get(index) else {
            return;
        };
        self.press(PlaybackCommand::SetRate(*rate), cx);
        // Said where it holds. Where it was turned down, as among people who watch
        // together, why was said already.
        let state = self.session.as_ref().map(PlaybackSession::state);
        if state.is_some_and(|state| (state.rate - rate).abs() < f64::EPSILON) {
            self.say(format!("{rate}×"), cx);
        }
    }

    /// One slower or faster, and no further than the slowest and the fastest.
    fn speed_step(&mut self, faster: bool, cx: &mut Context<Self>) {
        let now = self.speed();
        let to = if faster {
            (now + 1).min(SPEEDS.len() - 1)
        } else {
            now.saturating_sub(1)
        };
        self.set_speed(to, cx);
    }

    /// Says `what` on the picture for a moment: what a key or a wheel just did, which the
    /// bar may have no room to show, or no part for.
    fn say(&mut self, what: String, cx: &mut Context<Self>) {
        self.said = Some(what);
        // Replacing the task drops the countdown that was running.
        self.unsay = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAID_FOR).await;
            this.update(cx, |this, cx| {
                this.said = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Says how loud it is now.
    fn say_sound(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.session.as_ref().map(PlaybackSession::state) else {
            return;
        };
        let what = if state.muted {
            "Sound off".to_owned()
        } else {
            format!("Volume {:.0}%", state.volume * 100.)
        };
        self.say(what, cx);
    }

    /// Tries again what went wrong: what plays from where it was, or what there is to play
    /// at all where that never came.
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.problem = None;
        let Some(session) = &self.session else {
            return;
        };
        if session.state().current.is_some() {
            self.again(cx);
        } else {
            self.open(cx);
        }
        cx.notify();
    }

    /// Nothing plays any more, and there is something that did: it played to its end, or
    /// could not go on.
    fn over(&self) -> bool {
        self.session.as_ref().is_some_and(|session| {
            session.state().status == Status::Idle && session.queue().current().is_some()
        })
    }

    /// Asks the source what to play first, and plays it.
    fn open(&mut self, cx: &mut Context<Self>) {
        let opening = self.source.open();
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            this.update(cx, |this, cx| match opened {
                Ok(Opened { items, start }) => {
                    this.press(PlaybackCommand::SetQueue { items, start }, cx);
                }
                Err(problem) => {
                    this.problem = Some(problem);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Puts this program among what plays on the system and hears what the system asks of
    /// it: its media keys, a headset's button, controls of its own.
    fn list_on_the_system(&mut self, window: &Window, cx: &mut Context<Self>) {
        // The system speaks on a thread of its own choosing; this carries it to the UI's.
        let (sender, mut asked) = mpsc::unbounded();
        let entry = NowPlaying::new(crate::shot::for_the_system(window), move |pressed| {
            let _ = sender.unbounded_send(pressed);
        });
        let heard = cx.spawn(async move |this, cx| {
            while let Some(pressed) = asked.next().await {
                if this
                    .update(cx, |this, cx| this.pressed(pressed, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        self.system = Some((entry, heard));
    }

    /// What the system asked for. It comes from outside, so nothing in it is taken on trust:
    /// a place is no further than the end.
    fn pressed(&mut self, pressed: Pressed, cx: &mut Context<Self>) {
        let command = match pressed {
            Pressed::Play => Some(PlaybackCommand::Play),
            Pressed::Pause => Some(PlaybackCommand::Pause),
            Pressed::Toggle => Some(PlaybackCommand::TogglePause),
            Pressed::Next => Some(PlaybackCommand::Next),
            Pressed::Previous => Some(PlaybackCommand::Previous),
            // Where there is somewhere to go back to, stopping is going back there.
            Pressed::Stop if self.options.can_go_back => return cx.emit(Back),
            Pressed::Stop => Some(PlaybackCommand::Stop),
            Pressed::To(to) => self.loaded().map(|state| {
                PlaybackCommand::Seek(state.duration.map_or(to, |length| to.min(length)))
            }),
            Pressed::Step { forward, by } => {
                self.step_command(forward, by.unwrap_or(self.a_step()))
            }
        };
        if let Some(command) = command {
            self.dispatch(command, CommandSource::MediaKeys, cx);
        }
    }

    /// What plays, as the system is told: nothing until something is loaded.
    fn told(&self) -> Option<Told> {
        let state = self.loaded()?;
        Some(Told {
            title: self.title_line(),
            duration: state.duration,
            position: state.position,
            paused: state.paused,
        })
    }

    fn on_player_event(&mut self, event: PlayerEvent, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            session.handle_player_event(event, Instant::now());
        }
        self.skip_unasked(cx);
        self.settle(cx);
    }

    /// Something the user did in this window.
    fn press(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        self.dispatch(command, CommandSource::LocalUi, cx);
    }

    /// Every change to playback goes through here, and from here to the session, whoever
    /// asked for it.
    fn dispatch(
        &mut self,
        command: PlaybackCommand,
        source: CommandSource,
        cx: &mut Context<Self>,
    ) {
        let going_on = matches!(
            command,
            PlaybackCommand::TogglePause | PlaybackCommand::Play
        );
        // Asked to go on where something went wrong and nothing plays: tried again. While
        // it plays all the same, as without a file of subtitles, pause is pause.
        if going_on && self.problem.is_some() && self.loaded().is_none() {
            return self.retry(cx);
        }
        // And where it played to its end: from its start.
        let command = if going_on && self.over() {
            PlaybackCommand::Play
        } else {
            command
        };
        // What went wrong with one thing is not said over the next.
        if matches!(
            command,
            PlaybackCommand::Play
                | PlaybackCommand::PlayItem(_)
                | PlaybackCommand::Next
                | PlaybackCommand::Previous
        ) {
            self.problem = None;
        }
        let mut anew = false;
        if let PlaybackCommand::SelectTrack(kind, track) = &command {
            let drawn = *kind == TrackKind::Subtitle && self.drawn_on().is_some();
            // What is drawn into the picture goes away only with another picture: the
            // source, told of the pick, delivers what plays anew, with that on.
            anew = self.picked(*kind, *track) && drawn;
        }
        if let Some(session) = &mut self.session {
            session.dispatch(command, source, Instant::now());
            // How loud it is now is how loud the next thing plays, whoever turned it.
            let (volume, muted) = (session.state().volume, session.state().muted);
            if !self.options.scripted {
                sound::pick(Sound { volume, muted }, cx);
            }
        }
        if anew {
            return self.again(cx);
        }
        self.wake(cx);
        self.settle(cx);
    }

    /// Tells the source which track somebody asked for, whoever it was: one that keeps such
    /// choices goes back to them. Says whether it was told.
    fn picked(&mut self, kind: TrackKind, track: Option<TrackId>) -> bool {
        let Some(session) = &self.session else {
            return false;
        };
        let state = session.state();
        let playing = state.current.and_then(|current| self.items.get(&current));
        let Some(item) = playing else {
            return false;
        };
        let asked = track.map(|id| {
            let same = |track: &&player::Track| track.kind == kind && track.id == id;
            state.tracks.iter().find(same)
        });
        // A track the player does not have is no choice.
        if matches!(asked, Some(None)) {
            return false;
        }
        self.source.picked(item, kind, asked.flatten());
        true
    }

    /// Does what was asked from outside the window, in the name of `source`.
    pub fn request(&mut self, request: Request, source: CommandSource, cx: &mut Context<Self>) {
        let command = match request {
            Request::Command(command) => Some(command),
            Request::Track(kind, number) => self.numbered(kind, number, cx),
            Request::VolumeUp => return self.change_volume(1., source, cx),
            Request::VolumeDown => return self.change_volume(-1., source, cx),
            Request::ToggleMute => return self.toggle_mute(source, cx),
            Request::StepBack => self.step_command(false, self.a_step()),
            Request::StepForward => self.step_command(true, self.a_step()),
        };
        if let Some(command) = command {
            self.dispatch(command, source, cx);
        }
    }

    /// The command for the track the source counts as `number`. Where that is audio the
    /// source delivers by itself, it is told to, and there is no command.
    fn numbered(
        &mut self,
        kind: TrackKind,
        number: Option<i32>,
        cx: &mut Context<Self>,
    ) -> Option<PlaybackCommand> {
        let Some(number) = number else {
            // Only subtitles can be none.
            let none = PlaybackCommand::SelectTrack(kind, None);
            return (kind == TrackKind::Subtitle).then_some(none);
        };
        let item = self.playing_item()?;
        match self.source.numbered(item, kind, number)? {
            Numbered::Track(track) => Some(PlaybackCommand::SelectTrack(kind, Some(track))),
            Numbered::Audio(index) => {
                self.set_audio(index, cx);
                None
            }
            Numbered::Drawn(index) => {
                self.set_drawn(index, cx);
                None
            }
        }
    }

    /// What the session knows, while something is loaded.
    fn loaded(&self) -> Option<&PlaybackState> {
        let state = self.session.as_ref()?.state();
        (state.status == Status::Loaded).then_some(state)
    }

    /// How far a step goes: what the source says was chosen, or [`STEP`].
    fn a_step(&self) -> Duration {
        self.source.step().unwrap_or(STEP)
    }

    /// Goes a step forward or back, and no further than either end.
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(command) = self.step_command(forward, self.a_step()) {
            self.press(command, cx);
        }
    }

    /// The command for a step back or on, no further than either end.
    fn step_command(&self, forward: bool, by: Duration) -> Option<PlaybackCommand> {
        let state = self.loaded()?;
        let target = if forward {
            state.position.saturating_add(by)
        } else {
            state.position.saturating_sub(by)
        };
        let target = state.duration.map_or(target, |length| target.min(length));
        Some(PlaybackCommand::Seek(target))
    }

    /// Sets the volume, 0 to 1. With `heard`, above nothing that is sound on again as
    /// well: whoever turns it up, or puts it somewhere, wants to hear it. Whoever turns it
    /// down with the sound off may be making sure of it before the sound comes back.
    fn set_volume(
        &mut self,
        volume: f32,
        heard: bool,
        source: CommandSource,
        cx: &mut Context<Self>,
    ) {
        let Some(muted) = self.session.as_ref().map(|session| session.state().muted) else {
            return;
        };
        let volume = volume.clamp(0., 1.);
        // Not on the way of a drag, which goes through every volume down to nothing.
        if volume > 0. && !self.volume_drag {
            self.loud = volume;
        }
        self.dispatch(PlaybackCommand::SetVolume(volume), source, cx);
        if heard && muted && volume > 0. {
            self.dispatch(PlaybackCommand::SetMuted(false), source, cx);
        }
    }

    /// So many steps louder, or quieter for fewer than none.
    fn change_volume(&mut self, steps: f32, source: CommandSource, cx: &mut Context<Self>) {
        let Some(volume) = self.session.as_ref().map(|session| session.state().volume) else {
            return;
        };
        // Counted in whole steps, so that going up and down lands on the same values.
        let to = (volume * VOLUME_STEPS).round() + steps;
        self.set_volume(to / VOLUME_STEPS, steps > 0., source, cx);
        self.say_sound(cx);
    }

    /// Sound off if there is any and on if there is none: at the volume it last had, where
    /// it was turned all the way down.
    fn toggle_mute(&mut self, source: CommandSource, cx: &mut Context<Self>) {
        let Some(state) = self.session.as_ref().map(PlaybackSession::state) else {
            return;
        };
        if state.volume <= 0. {
            self.set_volume(self.loud, true, source, cx);
        } else {
            self.dispatch(PlaybackCommand::SetMuted(!state.muted), source, cx);
        }
        self.say_sound(cx);
    }

    /// A wheel turned over the picture or the bar: the volume, a step for each notch, or
    /// for as far on a trackpad. Not with a list open, which scrolls by itself.
    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return;
        }
        let turned = match event.delta {
            ScrollDelta::Lines(lines) => lines.y,
            ScrollDelta::Pixels(pixels) => f32::from(pixels.y) / WHEEL_STEP,
        };
        // Pushed away is louder, also where the system turns the wheel around.
        self.wheel += if crate::wheel::turned_around() {
            -turned
        } else {
            turned
        };
        let steps = self.wheel.trunc();
        if steps != 0. {
            self.wheel -= steps;
            self.change_volume(steps, CommandSource::LocalUi, cx);
        }
    }

    /// The user did something: the controls come back and stay a while.
    fn wake(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.idle) {
            cx.notify();
        }
        // A scripted run keeps the controls up, so that its picture of the window shows them.
        if self.options.scripted {
            return;
        }
        // Replacing the task drops the countdown that was running.
        self.hide = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HIDE_AFTER).await;
            this.update(cx, |this, cx| {
                this.idle = true;
                cx.notify();
            })
            .ok();
        }));
    }

    /// The bar's buttons as they stand now, from left to right.
    fn bar_buttons(&self) -> Vec<BarButton> {
        use BarButton as B;
        let several = self
            .session
            .as_ref()
            .is_some_and(|session| session.queue().len() > 1);
        // A step back and one forward, as the arrow keys do; the sound; and the lists of
        // tracks: none of them in a narrow window, the small one above the others
        // included. Their keys and a controller's buttons still work there.
        let offered = |button: B| button.list().is_some_and(|list| self.offers(list));
        // But the two steps wherever they fit beside what a narrow bar has: a finger
        // has no arrow keys, and the line is too short to drag to a place by.
        let rest = [
            several,
            several,
            true,
            offered(B::Options),
            platform::turns(),
            picture::can_fullscreen(),
        ];
        let rest = rest.into_iter().filter(|there| *there).count();
        let fit = platform::by_finger()
            && (rest + 2) as f32 * (SIGN_PAUSE + BAR_GAP) + 2. * EDGE <= self.across;
        let steps = (self.wide || fit) && self.loaded().is_some();
        [
            // Offered when there is more than one thing to play.
            (B::Previous, several),
            (B::Rewind, steps),
            (B::Pause, true),
            (B::Forward, steps),
            (B::Next, several),
            (B::Mute, self.wide),
            // Offered where there is a choice: any subtitles at all, a second audio track.
            (B::Subtitles, self.wide && offered(B::Subtitles)),
            (B::Audio, self.wide && offered(B::Audio)),
            (B::Options, offered(B::Options)),
            // On a phone, whose whole screen the app has: the screen on its side instead.
            (B::Turn, platform::turns()),
            (B::Fullscreen, picture::can_fullscreen()),
        ]
        .into_iter()
        .filter_map(|(button, there)| there.then_some(button))
        .collect()
    }

    /// The button the keys are on, while they are on the bar: the one to pause, where the
    /// one they were on is gone.
    fn bar_on(&self) -> Option<BarButton> {
        let at = self.bar_at?;
        let there = self.bar_buttons().contains(&at);
        Some(if there { at } else { BarButton::Pause })
    }

    /// Puts the keys on the bar, on the button to pause; they stay where they are if they
    /// are on it.
    fn onto_bar(&mut self, cx: &mut Context<Self>) {
        self.bar_at.get_or_insert(BarButton::Pause);
        self.wake(cx);
        cx.notify();
    }

    /// One button along the bar, and no further than its ends.
    fn bar_move(&mut self, forth: bool, cx: &mut Context<Self>) {
        let buttons = self.bar_buttons();
        let at = self
            .bar_on()
            .and_then(|on| buttons.iter().position(|b| *b == on));
        if let Some(at) = at {
            let last = buttons.len() - 1;
            let to = if forth {
                (at + 1).min(last)
            } else {
                at.saturating_sub(1)
            };
            self.bar_at = Some(buttons[to]);
        }
        self.wake(cx);
        cx.notify();
    }

    /// What a click on a button of the bar does, and the key that accepts while it is on it.
    fn bar_press(&mut self, button: BarButton, window: &mut Window, cx: &mut Context<Self>) {
        match button {
            BarButton::Previous => self.press(PlaybackCommand::Previous, cx),
            BarButton::Rewind => self.step(false, cx),
            BarButton::Pause => self.press(PlaybackCommand::TogglePause, cx),
            BarButton::Forward => self.step(true, cx),
            BarButton::Next => self.press(PlaybackCommand::Next, cx),
            BarButton::Mute => self.toggle_mute(CommandSource::LocalUi, cx),
            BarButton::Fullscreen => self.toggle_fullscreen(window, cx),
            BarButton::Turn => {
                self.turned = !self.turned;
                platform::turn(self.turned);
                self.wake(cx);
                cx.notify();
            }
            BarButton::Subtitles | BarButton::Audio | BarButton::Options => {
                if let Some(list) = button.list() {
                    self.toggle_menu(list, cx);
                }
            }
        }
        self.wake(cx);
    }

    /// The controls go out of the way only while something plays undisturbed.
    fn controls_shown(&self, cx: &App) -> bool {
        let playing = self.loaded().is_some_and(|state| !state.paused);
        !(self.idle && playing)
            // Nothing moves: what says why stays.
            || self.loaded().is_some_and(|state| state.buffering)
            || self.problem.is_some()
            || self.menu.is_some()
            || self.seek_bar.read(cx).dragging()
            || self.volume_drag
            || self.on_bar
    }

    /// What the file offers to choose from.
    fn tracks(&self) -> &[player::Track] {
        self.session
            .as_ref()
            .map_or(&[], |session| &session.state().tracks)
    }

    /// Switches to the next audio track or the next subtitles, if there is a choice.
    fn next_track(&mut self, kind: TrackKind, window: &mut Window, cx: &mut Context<Self>) {
        let offered = self.source_audio();
        if kind == TrackKind::Audio && !offered.is_empty() {
            let on = offered.iter().position(|audio| audio.on);
            return self.set_audio(on.map_or(0, |on| (on + 1) % offered.len()), cx);
        }
        // With subtitles of the source's among them, the next one is the next row of
        // their list: none, the player's, the source's.
        if kind == TrackKind::Subtitle && !self.source_drawn().is_empty() {
            let mut rows = self.menu_entries(Menu::Tracks(kind));
            // Not the row that leads to how they look.
            rows.retain(|row| matches!(row.pick, MenuPick::Track(..) | MenuPick::Drawn(_)));
            let on = rows.iter().position(|row| row.on).unwrap_or(0);
            return self.menu_pick(rows[(on + 1) % rows.len()].pick, window, cx);
        }
        if let Some(next) = tracks::next(self.tracks(), kind) {
            self.press(PlaybackCommand::SelectTrack(kind, next), cx);
        }
    }

    /// What follows what is playing and in how many seconds, once the end is near.
    fn next_up(&self) -> Option<(String, u64)> {
        let session = self.session.as_ref()?;
        let state = session.state();
        // A player may say it is a moment past the end, where what plays stays at its end.
        let left = state.duration?.saturating_sub(state.position);
        let next = session.queue().peek_next(Advance::Auto)?;
        // Not for something that is to play again by itself.
        let offered = state.status == Status::Loaded
            && left <= NEXT_UP
            && Some(next.queue_id) != state.current;
        // Seconds begun count, as on a clock that counts down.
        offered.then(|| {
            let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
            (next.title.clone(), seconds)
        })
    }

    /// The stretch that plays and can be skipped, if the source knew of one and nothing
    /// else is in the card's place: an open list, or what follows, which at the end is the
    /// same wish.
    fn skippable(&self) -> Option<Segment> {
        let state = self.session.as_ref()?.state();
        let segments = self.segments.get(&state.current?)?;
        let at = state.position;
        let within = |segment: &&Segment| segment.start <= at && at + SKIP_MARGIN < segment.end;
        let playing = state.status == Status::Loaded && self.menu.is_none();
        let found = segments.iter().find(within).copied();
        found.filter(|_| playing && self.next_up().is_none())
    }

    /// Goes to the end of the stretch that can be skipped. Where that is the end of what
    /// plays, what follows comes as it would by itself.
    fn skip(&mut self, cx: &mut Context<Self>) {
        if let Some(segment) = self.skippable() {
            self.press(PlaybackCommand::Seek(segment.end), cx);
        }
    }

    /// Skips the stretch that has begun where the source says to without being asked. Once
    /// for each: whoever goes back into one wants to see it, and gets the card.
    fn skip_unasked(&mut self, cx: &mut Context<Self>) {
        let current = self
            .session
            .as_ref()
            .and_then(|session| session.state().current);
        let (Some(current), Some(segment)) = (current, self.skippable()) else {
            return;
        };
        if self.source.skips_unasked() && self.skipped.insert((current, segment.start)) {
            self.press(PlaybackCommand::Seek(segment.end), cx);
        }
    }

    /// The card that offers to skip the stretch that plays, where the one for what follows
    /// would be.
    fn skip_card(&self, segment: Segment, cx: &mut Context<Self>) -> Stateful<Div> {
        let press = crate::legend::press_on_fill(pad::Button::Accept, cx);
        let button = parts::button("skip", Fill::White)
            .debug_selector(|| "skip".to_owned())
            // A click here is for the card, not for the picture behind it.
            .occlude()
            .on_mouse_move(cx.listener(|this, _, _, cx| this.wake(cx)))
            .child(press.map_or_else(
                || Icon::Skip.sized(20., theme::INK).into_any_element(),
                IntoElement::into_any_element,
            ))
            .child(skip_label(segment.kind))
            .on_click(cx.listener(|this, _, _, cx| this.skip(cx)));
        // Where the selection is while it is offered: what accepts does it.
        parts::ringed(button, true, 8.)
            .absolute()
            .right(sized(EDGE))
            .bottom(sized(CONTROLS_HEIGHT + 12.))
    }

    /// Makes what is playing the last: what follows it leaves the queue.
    fn stay(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        let current = session.state().current;
        let following: Vec<QueueId> = session
            .queue()
            .items()
            .iter()
            .map(|item| item.queue_id)
            .skip_while(|id| Some(*id) != current)
            .skip(1)
            .collect();
        // From the far end: what is next stays next until it goes itself, so nothing else is
        // fetched ahead in its place.
        for id in following.into_iter().rev() {
            self.press(PlaybackCommand::Remove(id), cx);
        }
    }

    /// The card that says what follows, to start it now or to let this be the last. It sits
    /// above the control bar, or where that would be.
    fn next_card(&self, title: String, seconds: u64, cx: &mut Context<Self>) -> Div {
        // What to press, for somebody at a controller, in the words of theirs.
        let now = crate::legend::press_on_fill(pad::Button::RightBumper, cx);
        let stay = crate::legend::press(pad::Button::Back, cx);
        let choice = |name: &'static str, fill: Fill| {
            parts::button(name, fill)
                .debug_selector(|| name.to_owned())
                .h(sized(36.))
                .px(sized(14.))
                .text_size(sized(14.))
        };
        parts::panel()
            .debug_selector(|| "next-up".to_owned())
            .absolute()
            .right(sized(EDGE))
            .bottom(sized(CONTROLS_HEIGHT + 12.))
            .w(sized(340.))
            .max_w_full()
            .flex()
            .flex_col()
            .gap(sized(2.))
            .p(sized(14.))
            .text_color(rgb(theme::TEXT))
            // A click here is for the card, not for the picture behind it.
            .occlude()
            .on_mouse_move(cx.listener(|this, _, _, cx| this.wake(cx)))
            .child(
                div()
                    .text_size(sized(13.))
                    .text_color(rgb(theme::TEXT_QUIET))
                    // Where it does not go on by itself, there is nothing to count.
                    .child(if self.source.goes_on() {
                        format!("Next in {seconds} s")
                    } else {
                        "Next".to_owned()
                    }),
            )
            .child(
                div()
                    .truncate()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .mt(sized(10.))
                    .flex()
                    .gap(sized(8.))
                    .child(
                        choice("next-now", Fill::White)
                            .child(now.map_or_else(
                                || Icon::Play.sized(16., theme::INK).into_any_element(),
                                IntoElement::into_any_element,
                            ))
                            .child("Play now")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.press(PlaybackCommand::Next, cx);
                            })),
                    )
                    .child(
                        choice("next-stay", Fill::Plain)
                            .children(stay)
                            // It has stopped already where nothing goes on by itself.
                            .child(if self.source.goes_on() {
                                "Stop after this"
                            } else {
                                "Not now"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.stay(cx))),
                    ),
            )
    }

    /// Changes the quality what plays comes in, and has what is playing located again to go
    /// on from where it is.
    fn set_quality(&mut self, index: usize, cx: &mut Context<Self>) {
        self.source.set_quality(index);
        self.again(cx);
    }

    /// The item that plays, as the source knows it.
    fn playing_item(&self) -> Option<&ItemId> {
        let current = self.session.as_ref()?.state().current?;
        self.items.get(&current)
    }

    /// The audio there is to choose from where the choice is the source's: what plays has
    /// no second audio track in it, and the source can deliver it with another.
    fn source_audio(&self) -> Vec<Quality> {
        let inside = tracks::of_kind(self.tracks(), TrackKind::Audio).count();
        let offered = self.playing_item().map(|item| self.source.audio(item));
        offered
            .filter(|offered| inside < 2 && offered.len() > 1)
            .unwrap_or_default()
    }

    /// Has the source deliver what plays with the audio at `index` of what it offers.
    fn set_audio(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.playing_item().cloned() {
            self.source.set_audio(&item, index);
            self.again(cx);
        }
    }

    /// The subtitles the source can draw into the picture of what plays.
    fn source_drawn(&self) -> Vec<Drawn> {
        let offered = self.playing_item().map(|item| self.source.drawn(item));
        offered.unwrap_or_default()
    }

    /// What the one of them that is on is called.
    fn drawn_on(&self) -> Option<String> {
        let mut offered = self.source_drawn().into_iter();
        offered.find(|drawn| drawn.on).map(|drawn| drawn.name)
    }

    /// Has the source draw those at `index` of what it offers into what plays.
    fn set_drawn(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.playing_item().cloned() else {
            return;
        };
        let Some(picked) = self.source_drawn().into_iter().nth(index) else {
            return;
        };
        self.source.set_drawn(&item, index);
        // The session would go back, after the load, to subtitles of the player's that
        // were picked before these, and have them on beside these.
        if let Some(session) = &mut self.session {
            session.wish(TrackKind::Subtitle, picked.language);
        }
        self.again(cx);
    }

    /// Has what plays located anew, after the source was told to deliver it differently,
    /// and goes on from where it was.
    fn again(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.session.as_ref().map(PlaybackSession::state) else {
            return;
        };
        let Some(current) = state.current else {
            return;
        };
        // A change made before the last one took hold goes on from where that one was to.
        let from = match self.go_on_from {
            Some((item, from)) if item == current => from,
            _ => state.position,
        };
        self.go_on_from = Some((current, from));
        self.press(PlaybackCommand::PlayItem(current), cx);
    }

    /// Goes to the next quality down, around to the best after the last.
    fn next_quality(&mut self, cx: &mut Context<Self>) {
        let qualities = self.source.qualities();
        if qualities.len() > 1 {
            let on = qualities.iter().position(|quality| quality.on);
            self.set_quality(on.map_or(0, |on| (on + 1) % qualities.len()), cx);
        }
    }

    /// Whether there is a choice to make in a list: a second audio track, any subtitles at
    /// all, a quality or a small window.
    fn offers(&self, menu: Menu) -> bool {
        match menu {
            Menu::Tracks(TrackKind::Audio) => {
                tracks::of_kind(self.tracks(), TrackKind::Audio).count() > 1
                    || !self.source_audio().is_empty()
            }
            Menu::Tracks(kind) => {
                tracks::of_kind(self.tracks(), kind).count() > 0
                    || (kind == TrackKind::Subtitle && !self.source_drawn().is_empty())
            }
            Menu::Look => self.offers(Menu::Tracks(TrackKind::Subtitle)),
            // How fast it plays is always there to pick.
            Menu::Quality | Menu::Speeds => true,
            Menu::Qualities => !self.source.qualities().is_empty(),
            Menu::Company => self.company.is_some(),
        }
    }

    /// Whether the window can be made small and kept above the others: where the platform
    /// has a way, and not while it fills the screen.
    fn offers_mini(&self) -> bool {
        self.can_mini && !self.fullscreen
    }

    /// Makes the window small and keeps it above the others, or puts it back as it was.
    fn toggle_mini(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let small = self.mini.is_none();
        if !self.can_mini || (small && picture::is_fullscreen(window)) {
            return;
        }
        if let Err(problem) = crate::on_top::keep(window, small) {
            log::warn!("the window stays where it is among the others: {problem}");
            return;
        }
        if let Some(size) = self.mini.take() {
            window.resize(size);
        } else {
            // As wide as `MINI_WIDTH` at most, in the shape it has.
            let size = window.viewport_size();
            let scale = (px(MINI_WIDTH) / size.width).min(1.);
            window.resize(gpui::size(size.width * scale, size.height * scale));
            self.mini = Some(size);
        }
        self.wake(cx);
        cx.notify();
    }

    /// Into full screen or out of it. A small window is put back as it was first.
    fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mini.is_some() && !picture::is_fullscreen(window) {
            self.toggle_mini(window, cx);
        }
        picture::toggle_fullscreen(window);
        self.wake(cx);
    }

    /// Opens a list, on the row of what is on, or closes it if it is the one open.
    fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = (self.menu != Some(menu) && self.offers(menu)).then_some(menu);
        let rows = self.menu_entries(menu);
        // On what is picked now, in a list of things to pick one of. The options and the
        // list about a group open on their first row, whatever switch is on in them.
        let on = rows.iter().position(|row| row.on);
        let one_of = !matches!(menu, Menu::Quality | Menu::Company);
        self.menu_row = on.filter(|_| one_of).unwrap_or(0);
        self.menu_scroll.scroll_to_item(self.menu_row);
        self.wake(cx);
        cx.notify();
    }

    /// Back from the open list: to the one it was got to from, on the row that led here,
    /// or else it closes. False if none was open.
    fn menu_back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.menu else {
            return false;
        };
        self.menu = menu.from();
        if let Some(from) = self.menu {
            let rows = self.menu_entries(from);
            let led = rows.iter().position(|row| row.pick == MenuPick::Open(menu));
            self.menu_row = led.unwrap_or(0);
            self.menu_scroll.scroll_to_item(self.menu_row);
        }
        self.wake(cx);
        cx.notify();
        true
    }

    /// Whether the player can hand sound on undecoded: nobody is offered it otherwise.
    fn can_pass_through(&self) -> bool {
        let session = self.session.as_ref();
        session.is_some_and(PlaybackSession::can_pass_through)
    }

    /// The rows of a list. Of tracks: one a track and nothing else, for subtitles one for
    /// none first and those the source draws into the picture last. The options are
    /// everything there is to set about what plays, a row to each thing, which says how it
    /// is set and leads to the list of all it can be: the quality, the speed, how subtitles
    /// look; then what goes on and off, sound handed on undecoded and the window small
    /// above the others, where the player and the platform can; and the way to the group:
    /// no button of a controller is left for lists of their own.
    fn menu_entries(&self, menu: Menu) -> Vec<MenuEntry> {
        match menu {
            // The source's audio, where the choice is its own.
            Menu::Tracks(TrackKind::Audio) if !self.source_audio().is_empty() => {
                let offered = self.source_audio().into_iter().enumerate();
                let rows = offered.map(|(index, audio)| MenuEntry {
                    detail: audio.detail,
                    on: audio.on,
                    ..MenuEntry::new(
                        index,
                        format!("audio-{index}"),
                        audio.name,
                        MenuPick::Audio(index),
                    )
                });
                rows.collect()
            }
            Menu::Tracks(kind) => {
                let listed = tracks::listed(self.tracks(), kind).into_iter();
                let mut offered: Vec<MenuEntry> = listed
                    .map(|(track, name, detail)| {
                        let TrackId(id) = track.id;
                        MenuEntry {
                            detail,
                            on: track.selected,
                            ..MenuEntry::new(
                                id.unsigned_abs() as usize + 1,
                                format!("track-{id}"),
                                name,
                                MenuPick::Track(kind, Some(track.id)),
                            )
                        }
                    })
                    .collect();
                if kind != TrackKind::Subtitle {
                    return offered;
                }
                let drawn = self.source_drawn().into_iter().enumerate();
                offered.extend(drawn.map(|(index, drawn)| MenuEntry {
                    detail: drawn.detail,
                    on: drawn.on,
                    ..MenuEntry::new(
                        usize::MAX - index,
                        format!("drawn-{index}"),
                        drawn.name,
                        MenuPick::Drawn(index),
                    )
                }));
                let none = MenuEntry {
                    on: offered.iter().all(|row| !row.on),
                    ..MenuEntry::new(0, "track-none", "Off", MenuPick::Track(kind, None))
                };
                [none].into_iter().chain(offered).collect()
            }
            // How big subtitles are, by itself the size of everything else, and how they
            // look: each row goes on to the next when picked, and round.
            Menu::Look => {
                let size = crate::size::after(self.sizes.subtitles());
                let mut rows = vec![MenuEntry::new(
                    0,
                    "subtitle-size",
                    "Size",
                    MenuPick::SubtitleSize(size),
                )];
                if self.sizes.subtitles_own() {
                    rows.push(MenuEntry::new(
                        1,
                        "subtitle-size-follows",
                        "Same size as everything else",
                        MenuPick::SubtitleSizeFollows,
                    ));
                }
                let parts = crate::subtitles::Part::ALL.into_iter().enumerate();
                rows.extend(parts.map(|(at, part)| MenuEntry {
                    stands: Some(part.stands(self.look).to_owned()),
                    ..MenuEntry::new(
                        2 + at,
                        format!("subtitle-{}", part.name().to_lowercase()),
                        part.name(),
                        MenuPick::SubtitleLook(part),
                    )
                }));
                rows
            }
            Menu::Quality => {
                let mut rows = Vec::new();
                // The lists of tracks, where the bar has no room for their buttons: a
                // phone held upright has no key for them either.
                for (key, kind) in [(7, TrackKind::Subtitle), (8, TrackKind::Audio)] {
                    let list = Menu::Tracks(kind);
                    if !self.wide && self.offers(list) {
                        rows.push(MenuEntry::new(
                            key,
                            format!("to-{}", list.title().to_lowercase()),
                            list.title(),
                            MenuPick::Open(list),
                        ));
                    }
                }
                let qualities = self.source.qualities();
                if !qualities.is_empty() {
                    let on = qualities.into_iter().find(|quality| quality.on);
                    rows.push(MenuEntry {
                        stands: on.map(|quality| quality.name),
                        ..MenuEntry::new(
                            0,
                            "qualities",
                            Menu::Qualities.title(),
                            MenuPick::Open(Menu::Qualities),
                        )
                    });
                }
                rows.push(MenuEntry {
                    stands: Some(format!("{}×", SPEEDS[self.speed()])),
                    ..MenuEntry::new(
                        1,
                        "speed",
                        Menu::Speeds.title(),
                        MenuPick::Open(Menu::Speeds),
                    )
                });
                // How subtitles look, here and not under their list: however many of them
                // a file has, it is three rows from the options' button.
                if self.offers(Menu::Look) {
                    rows.push(MenuEntry::new(
                        2,
                        "subtitle-look",
                        Menu::Look.title(),
                        MenuPick::Open(Menu::Look),
                    ));
                }
                if self.can_pass_through() {
                    rows.push(MenuEntry {
                        on: self.passthrough,
                        ..MenuEntry::new(
                            3,
                            "passthrough",
                            "Pass sound through to a receiver",
                            MenuPick::Passthrough,
                        )
                    });
                }
                if self.offers_mini() {
                    rows.push(MenuEntry {
                        on: self.mini.is_some(),
                        ..MenuEntry::new(4, "mini", "Picture in picture", MenuPick::Mini)
                    });
                }
                // The way to the list about the group, for a controller, which has no
                // button left for it.
                if let Some(company) = &self.company {
                    rows.push(MenuEntry {
                        stands: Some(company.members.to_string()),
                        ..MenuEntry::new(
                            5,
                            "company",
                            Menu::Company.title(),
                            MenuPick::Open(Menu::Company),
                        )
                    });
                }
                // Where what the keys do is to be found by somebody who does not know its
                // key: it is said nowhere unasked (docs/decisions/0067). Where there are
                // keys, that is: not on a phone or a television.
                if platform::keyboard() {
                    rows.push(MenuEntry {
                        stands: Some(crate::legend::KEY.to_owned()),
                        ..MenuEntry::new(6, "keys", "Keyboard shortcuts", MenuPick::Keys)
                    });
                }
                rows
            }
            Menu::Qualities => {
                let qualities = self.source.qualities().into_iter().enumerate();
                let rows = qualities.map(|(index, quality)| MenuEntry {
                    detail: quality.detail,
                    on: quality.on,
                    ..MenuEntry::new(
                        index,
                        format!("quality-{index}"),
                        quality.name,
                        MenuPick::Quality(index),
                    )
                });
                rows.collect()
            }
            Menu::Speeds => {
                let on = self.speed();
                let rows = SPEEDS.iter().enumerate().map(|(index, speed)| MenuEntry {
                    on: index == on,
                    ..MenuEntry::new(
                        index,
                        format!("speed-{index}"),
                        format!("{speed}×"),
                        MenuPick::Speed(index),
                    )
                });
                rows.collect()
            }
            Menu::Company => {
                // Staying first, where nothing happens; leaving last. Between them, while
                // the group plays something, the order it plays in and how it goes on.
                let order = self.company.as_ref().and_then(|company| company.order);
                let mut rows = vec![MenuEntry::new(
                    0,
                    "stay",
                    "Stay in the group",
                    MenuPick::Stay,
                )];
                if let Some((shuffled, repeat)) = order {
                    rows.push(MenuEntry {
                        on: shuffled,
                        ..MenuEntry::new(1, "group-shuffle", "Shuffle", MenuPick::GroupShuffle)
                    });
                    let stands = match repeat {
                        RepeatMode::Off => "Off",
                        RepeatMode::All => "All",
                        RepeatMode::One => "One",
                    };
                    rows.push(MenuEntry {
                        stands: Some(stands.to_owned()),
                        ..MenuEntry::new(2, "group-repeat", "Repeat", MenuPick::GroupRepeat)
                    });
                }
                rows.push(MenuEntry::new(
                    3,
                    "leave-group",
                    "Leave the group",
                    MenuPick::LeaveGroup,
                ));
                rows
            }
        }
    }

    /// Up or down the open list, and no further than its ends.
    fn menu_move(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(menu) = self.menu else {
            return;
        };
        let last = self.menu_entries(menu).len().saturating_sub(1);
        self.menu_row = if down {
            (self.menu_row + 1).min(last)
        } else {
            self.menu_row.saturating_sub(1)
        };
        self.menu_scroll.scroll_to_item(self.menu_row);
        self.wake(cx);
        cx.notify();
    }

    /// Does what a row is for, and closes the list, unless the row is one to go on
    /// setting: of sizes, of steps, a switch that shows what came of it.
    fn menu_pick(&mut self, pick: MenuPick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            MenuPick::SubtitleSize(step) => return self.size_subtitles(Some(step), cx),
            MenuPick::SubtitleSizeFollows => return self.size_subtitles(None, cx),
            MenuPick::Speed(index) => return self.set_speed(index, cx),
            MenuPick::SubtitleLook(part) => return self.look_step(part, true, cx),
            // On to that list, which is not the one open.
            MenuPick::Open(menu) => return self.toggle_menu(menu, cx),
            // Asked of whoever holds the view, with the list staying: the row says what
            // came of it once the group has it.
            MenuPick::GroupShuffle | MenuPick::GroupRepeat => {
                let order = self.company.as_ref().and_then(|company| company.order);
                let Some((shuffled, repeat)) = order else {
                    return;
                };
                let wish = if pick == MenuPick::GroupShuffle {
                    GroupWish::Shuffle(!shuffled)
                } else {
                    GroupWish::Repeat(match repeat {
                        RepeatMode::Off => RepeatMode::All,
                        RepeatMode::All => RepeatMode::One,
                        RepeatMode::One => RepeatMode::Off,
                    })
                };
                return cx.emit(wish);
            }
            // The switch stays to be looked at, flipped.
            MenuPick::Passthrough => {}
            _ => self.menu = None,
        }
        match pick {
            MenuPick::LeaveGroup => cx.emit(GroupWish::Leave),
            MenuPick::Keys => crate::legend::toggle_keys(cx),
            MenuPick::Mini => self.toggle_mini(window, cx),
            MenuPick::Track(kind, to) => self.press(PlaybackCommand::SelectTrack(kind, to), cx),
            MenuPick::Quality(index) => self.set_quality(index, cx),
            MenuPick::Audio(index) => self.set_audio(index, cx),
            MenuPick::Drawn(index) => self.set_drawn(index, cx),
            MenuPick::Passthrough => {
                self.passthrough = !self.passthrough;
                if let Some(session) = &mut self.session {
                    session.set_passthrough(self.passthrough);
                }
                self.source.set_passthrough(self.passthrough);
            }
            // Done above, or nothing to do but close the list.
            MenuPick::Open(_)
            | MenuPick::GroupShuffle
            | MenuPick::GroupRepeat
            | MenuPick::Stay
            | MenuPick::SubtitleSize(_)
            | MenuPick::SubtitleSizeFollows
            | MenuPick::Speed(_)
            | MenuPick::SubtitleLook(_) => {}
        }
        cx.notify();
    }

    /// Picks the row the keys are on.
    fn menu_pick_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.menu.map(|menu| self.menu_entries(menu));
        if let Some(row) = rows.as_ref().and_then(|rows| rows.get(self.menu_row)) {
            self.menu_pick(row.pick, window, cx);
        }
    }

    /// The open list, a panel over the picture's lower right: `wide` and `high` at most,
    /// `bottom` over the window's lower edge. A check at the end of what is on, a switch at
    /// the end of what goes on and off, a sign on at the end of what leads to another
    /// list, the row the keys are on lit. What has no room is scrolled to, under the name
    /// of the list.
    fn open_menu(
        &self,
        menu: Menu,
        (wide, high, bottom): (f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let mut rows = Vec::new();
        for (index, row) in self.menu_entries(menu).into_iter().enumerate() {
            let steps = matches!(row.pick, MenuPick::SubtitleSize(_)).then(|| {
                let pick = cx.listener(|this, step: &usize, _, cx| {
                    this.size_subtitles(Some(*step), cx);
                });
                crate::size::steps("subtitle-steps", self.sizes.subtitles(), pick)
            });
            // What it stands at, at its end: a key as a key.
            let stands = row.stands.map(|stands| {
                if row.pick == MenuPick::Keys {
                    crate::legend::cap(stands)
                } else {
                    div().flex_none().child(stands)
                }
            });
            // What goes on and off says so with a switch; of what there is one to pick,
            // the one that is on has the check; what leads on says so.
            let end = match row.pick {
                MenuPick::Passthrough | MenuPick::Mini | MenuPick::GroupShuffle => {
                    Some(parts::switch(row.on))
                }
                MenuPick::Open(_) => Some(div().child(Icon::Forth.sized(14., theme::TEXT_QUIET))),
                _ if row.on => Some(div().child(Icon::Check.sized(18., theme::VOLT))),
                _ => None,
            };
            // Over the first of a kind, what is said of all of it; a line over what is no
            // track to pick.
            let group = match row.pick {
                // How it comes now, which a quality is what changes.
                MenuPick::Quality(0) => self.note().map(|note| {
                    parts::group(note)
                        .debug_selector(|| "delivery".to_owned())
                        .pt(sized(0.))
                        .font_weight(gpui::FontWeight::NORMAL)
                }),
                // Which group, and with whom.
                MenuPick::Stay => self.company.as_ref().map(|company| {
                    parts::group(format!("{} · {}", company.name, company.with))
                        .debug_selector(|| "company-named".to_owned())
                        .pt(sized(0.))
                }),
                MenuPick::LeaveGroup => Some(parts::rule()),
                _ => None,
            };
            let (selector, pick) = (row.selector, row.pick);
            let detail = row.detail.map(|detail| {
                div()
                    .truncate()
                    .text_size(sized(13.))
                    .font_weight(gpui::FontWeight::NORMAL)
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(detail)
            });
            let line = parts::row(("menu-row", row.key), index == self.menu_row)
                .debug_selector(move || selector)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().child(row.name))
                        .children(detail),
                )
                .child(
                    parts::row_end()
                        .children(stands)
                        .children(steps)
                        .children(end),
                )
                // The selection is where the pointer is: one row is lit, not two.
                .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                    if *over && parts::selecting(window) && this.menu_row != index {
                        this.menu_row = index;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.menu_pick(pick, window, cx);
                }));
            // One child for each row, whatever stands over it: the list is scrolled to a
            // row by its place among them.
            let whole = div()
                .flex_none()
                .flex()
                .flex_col()
                .children(group)
                .child(line);
            rows.push(whole);
        }
        // What the list is of stays in place over the rows, which scroll under it; before
        // it the way back, in a list that was got to from another.
        let back = menu.from().map(|_| {
            parts::sign("menu-back", Icon::Back, 32.)
                .debug_selector(|| "menu-back".to_owned())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.menu_back(cx);
                }))
        });
        let named = div()
            .flex_none()
            .min_h(sized(40.))
            .pl(sized(if back.is_some() { 2. } else { 12. }))
            .pr(sized(12.))
            .pb(sized(4.))
            .flex()
            .items_center()
            .gap(sized(4.))
            .text_size(sized(16.))
            .font_weight(gpui::FontWeight::BOLD)
            .children(back)
            .child(menu.title());
        parts::panel()
            .id("menu")
            .debug_selector(|| "menu".to_owned())
            .absolute()
            .right(sized(LIST_EDGE))
            .bottom(sized(bottom))
            .w(sized(LIST.min(wide)))
            .max_h(sized(high))
            .flex()
            .flex_col()
            .text_color(rgb(theme::TEXT))
            .text_size(sized(15.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            // A click here is for the list, not for what is behind it.
            .occlude()
            .on_mouse_move(cx.listener(|this, _, _, cx| this.wake(cx)))
            .child(named)
            .child(crate::scrollbar::beside(
                div()
                    .id("menu-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.menu_scroll)
                    .flex()
                    .flex_col()
                    .children(rows),
                "menu-bar",
                &self.menu_scroll,
            ))
    }

    /// Answers what the session asks for until it asks for nothing more, then tells the source
    /// what is due to be told.
    fn settle(&mut self, cx: &mut Context<Self>) {
        loop {
            let Some(session) = &mut self.session else {
                return;
            };
            let events = session.take_events();
            if events.is_empty() {
                break;
            }
            for event in events {
                match event {
                    SessionEvent::SourceNeeded {
                        queue_id, item_id, ..
                    } => self.locate(queue_id, item_id, cx),
                    SessionEvent::PlayerError(error) => self.problem = Some(error.to_string()),
                    // Said, so that a key that does nothing here says why.
                    SessionEvent::CommandRejected { reason, .. } => {
                        self.say(reason.to_owned(), cx);
                    }
                    SessionEvent::StateChanged
                    | SessionEvent::PositionChanged
                    | SessionEvent::QueueChanged => {}
                }
            }
        }
        let due = match &self.session {
            Some(session) => self.reports.update(session.state(), Instant::now()),
            None => Vec::new(),
        };
        for report in due {
            self.report(report);
        }
        if let Some(session) = &self.session {
            let (position, duration) = (session.state().position, session.state().duration);
            let previews = session.queue().current().and_then(|current| {
                let previews = self.previews.get(&current.queue_id)?;
                Some((current.queue_id, previews.clone()))
            });
            self.seek_bar.update(cx, |bar, cx| {
                bar.set(position, duration, cx);
                bar.set_previews(previews, cx);
            });
            // The display stays on while something plays, and only then.
            let state = session.state();
            let watching = state.status == Status::Loaded && !state.paused;
            if watching && self.awake.is_none() {
                self.awake = Some(KeepAwake::new("playing video"));
            } else if !watching {
                self.awake = None;
            }
            // On Wayland it is asked for the window's surface, which the picture has.
            #[cfg(target_os = "linux")]
            if let Some(picture) = &mut self.picture {
                picture.keep_awake(watching);
            }
            // The window is called after what plays.
            if let Some(current) = session.queue().current() {
                self.title.clone_from(&current.title);
            }
            // Idle after something played, and not because of a problem: it is over.
            if session.state().status != Status::Idle {
                self.started = true;
            } else if std::mem::take(&mut self.started) && self.problem.is_none() {
                cx.emit(Finished);
            }
        }
        let told = self.told();
        if let Some((system, _)) = &mut self.system {
            system.tell(told.as_ref());
        }
        self.wait_for_what_is_due(cx);
        cx.notify();
    }

    /// What was put off until a moment is done at that moment: a group that watches
    /// together has all its members play at one (docs/decisions/0071).
    fn wait_for_what_is_due(&mut self, cx: &mut Context<Self>) {
        let due = self
            .session
            .as_ref()
            .and_then(PlaybackSession::next_deadline);
        if due == self.due.as_ref().map(|(at, _)| *at) {
            return;
        }
        // Replacing the task drops the wait that was running.
        self.due = due.map(|at| {
            let wait = cx.spawn(async move |this, cx| {
                let left = at.saturating_duration_since(Instant::now());
                cx.background_executor().timer(left).await;
                this.update(cx, |this, cx| {
                    this.due = None;
                    if let Some(session) = &mut this.session {
                        session.poll(Instant::now());
                    }
                    this.settle(cx);
                })
                .ok();
            });
            (at, wait)
        });
    }

    /// Gets the session what it needs to play an item, from the source.
    fn locate(&mut self, queue_id: QueueId, item: ItemId, cx: &mut Context<Self>) {
        let locating = self.source.locate(&item, &self.capabilities);
        self.items.insert(queue_id, item);
        let asked = self.located.get(&queue_id).map_or(0, |asked| asked + 1);
        self.located.insert(queue_id, asked);
        cx.spawn(async move |this, cx| {
            let located = locating.await;
            this.update(cx, |this, cx| {
                if this.located.get(&queue_id) != Some(&asked) {
                    // Asked again since, as after a second change of quality: that answer
                    // is the one to play.
                    return;
                }
                match located {
                    Ok(Located {
                        mut request,
                        note,
                        previews,
                        segments,
                    }) => {
                        this.segments.insert(queue_id, segments);
                        match previews {
                            Some(previews) => this.previews.insert(queue_id, previews),
                            None => this.previews.remove(&queue_id),
                        };
                        if let Some((_, from)) =
                            this.go_on_from.take_if(|(item, _)| *item == queue_id)
                        {
                            request.start = from;
                        }
                        if let Some(note) = note {
                            this.notes.insert(queue_id, note);
                        }
                        if let Some(session) = &mut this.session {
                            session.provide_source(queue_id, request);
                        }
                    }
                    Err(problem) => this.problem = Some(problem),
                }
                this.settle(cx);
            })
            .ok();
        })
        .detach();
    }

    fn report(&mut self, report: Report) {
        // Kept after it stopped: the same entry of the queue may start again, as when it is
        // located anew, and that start is asked for before this stop is told.
        if let Some(item) = self.items.get(&report.item).cloned() {
            self.source.report(&item, report);
        }
    }

    /// Ends playback. The source is told where it stopped and given a moment to pass that on;
    /// then the player goes, which stops the drawing before mpv shuts down. Dropping the view
    /// does the same; this is for when the view outlives what it played, as at quitting.
    pub fn stop(&mut self) {
        self.awake = None;
        if std::mem::take(&mut self.turned) {
            platform::turn(false);
        }
        #[cfg(target_os = "linux")]
        if let Some(picture) = &mut self.picture {
            picture.keep_awake(false);
        }
        if let Some((system, _)) = &mut self.system {
            system.tell(None);
        }
        if let Some(report) = self.reports.finish() {
            self.report(report);
        }
        self.source.finish();
        self.session = None;
    }

    /// What plays and how, in a line.
    #[cfg(test)]
    fn status_line(&self) -> String {
        format!("{}  ·  {}", self.title_line(), self.status())
    }

    /// What plays, in one line: a source may give its name in two, what it is of (a
    /// series) and under it which of that (the episode), as the heading shows them.
    fn title_line(&self) -> String {
        self.title.replace('\n', " · ")
    }

    /// A few words from the source on how what plays is delivered: said with the
    /// qualities, which are what changes it.
    fn note(&self) -> Option<String> {
        let current = self.session.as_ref()?.state().current?;
        self.notes.get(&current).cloned()
    }

    /// What there is to say of what plays that nothing else on the screen says, after its
    /// name: not whether it plays, which the button for that shows, nor that it is waited
    /// for, which the sign that turns shows (docs/decisions/0067).
    fn status(&self) -> String {
        // Which of a series, where the source says so under its name.
        let which = self.title.split_once('\n').map(|(_, which)| which);
        // Said only when it happens: asking for it is not enough (`Player::set_passthrough`).
        let passed = self.passed_through().then_some("sound passed through");
        // How fast, where that is not as it was made.
        let speed = SPEEDS[self.speed()];
        let speed = (speed != 1.).then(|| format!("{speed}×"));
        let more = which.into_iter().chain(passed);
        let more: Vec<&str> = more.chain(speed.as_deref()).collect();
        more.join("  ·  ")
    }

    /// The sound leaves undecoded.
    fn passed_through(&self) -> bool {
        let state = self.session.as_ref().map(PlaybackSession::state);
        state.is_some_and(|state| state.passed_through)
    }

    /// What a controller's buttons and the keys do now, for the line that says so.
    #[allow(clippy::type_complexity)]
    fn said(
        &self,
    ) -> (
        Vec<(pad::Button, &'static str)>,
        Vec<(&'static str, &'static str)>,
    ) {
        let says: &[(pad::Button, &str)] = if self.on_steps() {
            &keys::PAD_STEPS_LEGEND
        } else if self.on_speed() {
            &keys::PAD_SPEED_LEGEND
        } else if self.menu.is_some() {
            &keys::PAD_LIST_LEGEND
        } else if self.skippable().is_some() {
            &keys::PAD_SKIP_LEGEND
        } else {
            &keys::PAD_LEGEND
        };
        let keys: &[(&str, &str)] = if self.on_steps() {
            &keys::KEYS_STEPS_LEGEND
        } else if self.on_speed() {
            &keys::KEYS_SPEED_LEGEND
        } else if self.menu.is_some() {
            &keys::KEYS_LIST_LEGEND
        } else if self.skippable().is_some() {
            &keys::KEYS_SKIP_LEGEND
        } else {
            &keys::KEYS_LEGEND
        };
        // While nothing moves, what pauses plays.
        let state = self.session.as_ref().map(PlaybackSession::state);
        let still = self.over() || state.is_some_and(|state| state.paused);
        let word = |word| {
            if still && word == "pause" {
                "play"
            } else {
                word
            }
        };
        (
            says.iter()
                .map(|(press, what)| (*press, word(what)))
                .collect(),
            keys.iter()
                .map(|(press, what)| (*press, word(what)))
                .collect(),
        )
    }

    /// The top of the window: the way back if there is one, what plays, and what went wrong if
    /// anything did.
    fn heading(&self, cx: &mut Context<Self>) -> Div {
        let status = self.status();
        let back = self.options.can_go_back.then(|| {
            parts::sign("back", Icon::Back, SIGN)
                .debug_selector(|| "back".to_owned())
                // A click here is for the button, not for the picture behind it.
                .occlude()
                .tooltip(|_, cx| cx.new(|_| Tip("Back", "esc", false)).into())
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Back)))
        });
        // The group that watches along: that it is on, how many are in it, and the way to
        // what there is to do about it.
        let company = self.company.as_ref().map(|company| {
            div()
                .id("together")
                .debug_selector(|| "together".to_owned())
                .flex_none()
                .h(sized(40.))
                .px(sized(10.))
                .flex()
                .items_center()
                .gap(sized(6.))
                .rounded_full()
                .cursor_pointer()
                .hover(|style| style.bg(rgba(theme::ON_PICTURE_HOVER)))
                .active(|style| style.bg(rgba(theme::ON_PICTURE_PRESSED)))
                // A click here is for the sign, not for the picture behind it.
                .occlude()
                .tooltip(|_, cx| {
                    cx.new(|_| Tip("Watching together", "shift-g", false))
                        .into()
                })
                .child(Icon::Users.sized(20., theme::VOLT))
                .child(
                    div()
                        .text_size(sized(14.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(company.members.to_string()),
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Company, cx)))
        });
        let plate = || {
            div()
                .px(sized(12.))
                .py(sized(8.))
                .rounded(sized(8.))
                .bg(rgba(theme::OVER))
                .text_color(rgb(theme::TEXT))
                .text_size(sized(14.))
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            // What is read here is read on the picture darkened towards the top.
            .bg(parts::scrim(
                Edge::Top,
                rgba(theme::SCRIM_PLAYER),
                rgba(theme::SCRIM_PLAYER_END),
            ))
            .pt(sized(16.))
            .px(sized(EDGE - 8.))
            .pb(sized(40.))
            .flex()
            .flex_col()
            .items_start()
            .gap(sized(10.))
            .text_color(rgb(theme::TEXT))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(sized(6.))
                    .children(back)
                    // A long name is cut short, and what it is doing stays said under it.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(sized(8.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(sized(18.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(match self.title.split_once('\n') {
                                        Some((of, _)) => of.to_owned(),
                                        None => self.title.clone(),
                                    }),
                            )
                            .when(!status.is_empty(), |name| {
                                name.child(
                                    div()
                                        .text_size(sized(14.))
                                        .text_color(rgb(theme::TEXT_SOFT))
                                        .child(status),
                                )
                            }),
                    )
                    .children(company),
            )
            .children(self.problem.clone().map(|problem| {
                // Tried again by a click here, and by the keys and buttons that play where
                // nothing plays any more.
                let again = self.session.is_some().then(|| {
                    parts::button("retry", Fill::Plain)
                        .debug_selector(|| "retry".to_owned())
                        .h(sized(32.))
                        .px(sized(12.))
                        .occlude()
                        .child(Icon::Again.sized(16., theme::TEXT))
                        .child("Try again")
                        .on_click(cx.listener(|this, _, _, cx| this.retry(cx)))
                });
                plate()
                    .ml(sized(8.))
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap(sized(12.))
                    .child(div().min_w_0().text_color(rgb(theme::WRONG)).child(problem))
                    .children(again)
            }))
    }

    /// What a controller's buttons do, while one is in use, or the keys when they are
    /// asked for: over the controls, on as many lines as it takes, so that none of it is
    /// cut in a narrow window.
    fn legend(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (says, keys) = self.said();
        let line = crate::legend::line(&says, &keys, cx)?;
        Some(
            div()
                .absolute()
                .left(sized(EDGE))
                .right(sized(EDGE))
                .bottom(sized(CONTROLS_HEIGHT + 12.))
                .flex()
                .child(line.flex_shrink(1.).flex_wrap().gap_y(sized(6.))),
        )
    }

    /// The volume as a line to drag, as the seek bar is one: `level` of the way along.
    fn volume_bar(level: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let view = cx.weak_entity();
        div()
            .id("volume")
            .debug_selector(|| "volume".to_owned())
            .relative()
            .flex_none()
            .w(sized(VOLUME_WIDTH))
            .h(sized(seek_bar::line_height()))
            // Room for the knob at either end.
            .mx(sized(8.))
            .cursor_pointer()
            .child(seek_bar::line(level, true, theme::WHITE))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bar, (), window, _| follow_volume(bar, view, window),
                )
                .absolute()
                .size_full(),
            )
            .tooltip(|_, cx| cx.new(|_| Tip("Volume", "up down", true)).into())
    }

    /// The bottom of the window: the seek bar across it, and under that the buttons, what
    /// plays and how loud to the left, what can be picked and the window to the right.
    fn controls(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let state = self.session.as_ref().map(PlaybackSession::state);
        let playing = self.loaded().is_some_and(|state| !state.paused);
        let (volume, muted) = state.map_or((1., false), |state| (state.volume, state.muted));
        // Each says what it is for and its key to the pointer that rests on it. The one
        // whose list is open is lit, or a list got to from its list, and says nothing: its
        // list stands right over it, and says what it is.
        let open = self.menu.map(|menu| menu.from().unwrap_or(menu));
        // The button the keys are on has the line around it, while no list has them.
        let on = self.bar_on().filter(|_| self.menu.is_none());
        let full = picture::is_fullscreen(window);
        let button = |button: BarButton| {
            use BarButton as B;
            let (icon, says, key) = match button {
                B::Previous => (Icon::Previous, "Previous", "p"),
                B::Rewind => (Icon::Rewind, "Back 10 seconds", "left"),
                B::Pause if playing => (Icon::Pause, "Pause", "space"),
                B::Pause if self.problem.is_some() && self.loaded().is_none() => {
                    (Icon::Again, "Try again", "space")
                }
                B::Pause if self.over() => (Icon::Again, "Play again", "space"),
                B::Pause => (Icon::Play, "Play", "space"),
                B::Forward => (Icon::Forward, "Forward 10 seconds", "right"),
                B::Next => (Icon::Next, "Next", "n"),
                B::Mute if muted || volume <= 0. => (Icon::Muted, "Sound on", "m"),
                B::Mute => (Icon::Volume, "Mute", "m"),
                B::Subtitles => (Icon::Subtitles, "Subtitles", "shift-s"),
                B::Audio => (Icon::Audio, "Audio", "shift-a"),
                B::Options => (Icon::Options, "Options", "shift-q"),
                // No key: where the screen turns there are none.
                B::Turn if self.turned => (Icon::Turn, "Turn back", ""),
                B::Turn => (Icon::Turn, "Turn sideways", ""),
                B::Fullscreen if full => (Icon::Windowed, "Leave full screen", "f"),
                B::Fullscreen => (Icon::Fullscreen, "Full screen", "f"),
            };
            let lit = open.is_some() && open == button.list();
            let points = if button == B::Pause { SIGN_PAUSE } else { SIGN };
            let sign = parts::sign(button.name(), icon, points)
                .debug_selector(|| button.name().to_owned())
                .when(lit, |sign| sign.bg(rgba(theme::ON_PICTURE)))
                .when(!lit, |sign| {
                    sign.tooltip(move |_, cx| cx.new(|_| Tip(says, key, true)).into())
                })
                // While the keys are on the bar, they are on what the pointer is on.
                .on_hover(cx.listener(move |this, over: &bool, window, cx| {
                    let over = *over && parts::selecting(window);
                    if over && this.bar_at.is_some_and(|at| at != button) {
                        this.bar_at = Some(button);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.bar_press(button, window, cx);
                }));
            parts::ringed(sign, on == Some(button), points / 2.)
        };
        let (left, right): (Vec<_>, Vec<_>) = self
            .bar_buttons()
            .into_iter()
            .partition(|button| *button <= BarButton::Mute);
        let left: Vec<_> = left.into_iter().map(&button).collect();
        let right: Vec<_> = right.into_iter().map(&button).collect();
        let buttons = div()
            .flex()
            .items_center()
            // Further apart for a finger, which is wider than a pointer.
            .gap(sized(if platform::by_finger() { BAR_GAP } else { 2. }))
            .children(left)
            // The sound's line after its button. With the sound off it is empty, whatever
            // the volume waits at. None where the device has keys of its own for it.
            .children(
                (self.wide && !platform::own_volume())
                    .then(|| Self::volume_bar(if muted { 0. } else { volume }, cx)),
            )
            .child(div().flex_1())
            .children(right);
        div()
            .id("controls")
            .absolute()
            .left(sized(EDGE - 8.))
            .right(sized(EDGE - 8.))
            .bottom(sized(12.))
            .flex()
            .flex_col()
            .gap(sized(4.))
            .text_color(rgb(theme::TEXT))
            // A click here is for the controls, not for what is behind them.
            .occlude()
            .on_mouse_move(cx.listener(|this, _, _, cx| this.wake(cx)))
            // Leaving it is a sign of life like any: the controls go a while after, not at
            // once.
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                this.on_bar = *on;
                this.wake(cx);
            }))
            .on_scroll(cx.listener(|this, event, _, cx| this.wheel(event, cx)))
            .child(div().px(sized(8.)).flex().child(self.seek_bar.clone()))
            .child(buttons)
    }

    /// A scripted run's verdict: prints what happened and shuts playback down. True if the
    /// picture moved and nothing went wrong.
    pub fn check(&mut self, cx: &App) -> bool {
        let (status, position) = match self.session.as_ref().map(PlaybackSession::state) {
            Some(state) => (
                format!(
                    "{:?} paused={} volume={:.2} muted={}",
                    state.status, state.paused, state.volume, state.muted
                ),
                state.position,
            ),
            None => ("no session".to_owned(), Duration::ZERO),
        };
        // `None` where the picture is drawn by someone who does not count (mpv's own window).
        let frames = self.picture.as_ref().and_then(Picture::frames_drawn);
        let drawn = frames.map_or_else(|| "unknown".to_owned(), |frames| frames.to_string());
        // Which of the things to play is playing, as "2/3".
        let place = self.session.as_ref().and_then(|session| {
            let (queue, current) = (session.queue(), session.queue().current()?);
            let at = queue
                .items()
                .iter()
                .position(|item| item.queue_id == current.queue_id)?;
            Some(format!("{}/{}", at + 1, queue.len()))
        });
        // Where the audio is the source's to choose, it is the source that knows which.
        let delivered = self.source_audio().into_iter().find(|audio| audio.on);
        let (audio, subtitles) = (
            delivered
                .map(|audio| audio.name)
                .or_else(|| tracks::selected(self.tracks(), TrackKind::Audio)),
            match (
                self.drawn_on(),
                tracks::selected(self.tracks(), TrackKind::Subtitle),
            ) {
                // Both at once is a fault, and is to be seen.
                (Some(drawn), Some(track)) => Some(format!("{drawn} + {track}")),
                (drawn, track) => drawn.or(track),
            },
        );
        let next = self
            .next_up()
            .map(|(title, seconds)| format!("{title} in {seconds} s"));
        let pointed = self.seek_bar.read(cx).pointing();
        let from_the_source = match self.source.summary() {
            summary if summary.is_empty() => summary,
            summary => format!(" {summary}"),
        };
        // An open list, by the row the keys are on.
        let list = self.menu.map(|menu| {
            let rows = self.menu_entries(menu);
            let on = rows.get(self.menu_row).map(|row| row.name.clone());
            format!(
                "{} of {}: {}",
                self.menu_row + 1,
                rows.len(),
                on.unwrap_or_default()
            )
        });
        let list = list.map_or_else(String::new, |list| format!(" list={list:?}"));
        // And the button of the bar the keys are on, while they are on it.
        let bar = self.bar_on().map(BarButton::name);
        let bar = bar.map_or_else(String::new, |bar| format!(" bar={bar}"));
        let company = self.company.as_ref().map_or_else(String::new, |company| {
            format!(" together={:?} members={}", company.name, company.members)
        });
        let skip = self.skippable().map(|segment| skip_label(segment.kind));
        let skip = skip.map_or_else(String::new, |skip| format!(" skip={skip:?}"));
        let passed = self.passed_through();
        // Said only where the system has this program among what plays.
        let listed = self
            .system
            .as_ref()
            .is_some_and(|(system, _)| system.holds());
        let listed = if listed { " listed=true" } else { "" };
        // What the player counts of frames that came late, where it does.
        let late = self.session.as_ref().and_then(PlaybackSession::late_frames);
        let late = late.map_or_else(String::new, |late| {
            format!(" dropped={} delayed={}", late.dropped, late.delayed)
        });
        println!(
            "check: status={status} item={place:?} audio={audio:?} passed={passed} subtitles={subtitles:?}{list}{bar}{company}{skip}{listed} next={next:?} pointed={pointed:?} position={:.2}s frames={drawn}{late} title={:?}{from_the_source} problem={:?}",
            position.as_secs_f64(),
            self.title_line(),
            self.problem
        );
        self.stop();
        // Frames that cannot be counted do not count against it.
        let picture_moved = self.picture.is_some() && frames.is_none_or(|frames| frames > 0);
        self.problem.is_none() && picture_moved && position > Duration::from_secs(1)
    }
}

/// What the card that offers to skip a stretch says.
fn skip_label(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Intro => "Skip intro",
        SegmentKind::Outro => "Skip credits",
        SegmentKind::Recap => "Skip recap",
        SegmentKind::Preview => "Skip preview",
        SegmentKind::Commercial => "Skip ad",
    }
}

/// Closing the window ends playback the same way.
impl Drop for PlayerView {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Listens to the pointer for one frame's line of the volume, which follows it at once,
/// held down. Moves and the release are followed all over the window, so a drag that
/// leaves the line goes on.
fn follow_volume(bar: Bounds<Pixels>, view: WeakEntity<PlayerView>, window: &mut Window) {
    let at = move |x| seek_bar::fraction_at(x, bar);
    let pressed = view.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && bar.contains(&event.position)
        {
            pressed
                .update(cx, |this, cx| {
                    this.volume_drag = true;
                    this.set_volume(at(event.position.x), true, CommandSource::LocalUi, cx);
                })
                .ok();
        }
    });
    let moved = view.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        moved
            .update(cx, |this, cx| {
                if !this.volume_drag {
                    return;
                }
                // The release can be lost, for one when it happens over another window.
                if event.dragging() {
                    this.set_volume(at(event.position.x), true, CommandSource::LocalUi, cx);
                } else {
                    this.volume_drag = false;
                    cx.notify();
                }
            })
            .ok();
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            view.update(cx, |this, cx| {
                if std::mem::take(&mut this.volume_drag) {
                    let volume = this.session.as_ref().map(|session| session.state().volume);
                    if let Some(volume) = volume.filter(|volume| *volume > 0.) {
                        this.loud = volume;
                    }
                    this.wake(cx);
                    cx.notify();
                }
            })
            .ok();
        }
    });
}

impl Render for PlayerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        parts::selecting(window);
        if let Some(picture) = &self.picture {
            picture.sync(window);
        }
        self.fullscreen = picture::is_fullscreen(window);
        self.take_sizes(cx);
        self.take_sound(cx);
        // Windows says that the pointer left the window, and nothing to what was under it.
        if cfg!(target_os = "windows") && !window.is_window_hovered() {
            self.on_bar = false;
            self.on_picture = false;
        }
        self.wide = window.viewport_size().width >= px(NARROW * crate::size::times(window));
        self.across = f32::from(window.viewport_size().width) / crate::size::times(window);
        let shown = self.controls_shown(cx);
        // The keys are on the bar only while it is there to see.
        if !shown {
            self.bar_at = None;
        }
        // With the controls out of the way the pointer is too, until it moves: it would
        // lie on the picture. Only where it is on the picture: elsewhere it is not ours.
        if shown {
            self.pointer_away = false;
        } else if !self.pointer_away && self.on_picture {
            self.pointer_away = true;
            window.defer(cx, pad::pointer_away);
        }
        // Subtitles keep clear of the control bar while it shows.
        let height = f32::from(window.viewport_size().height);
        let covered = if shown && height > 0. {
            CONTROLS_HEIGHT * crate::size::times(window) / height
        } else {
            0.
        };
        if covered != self.covered {
            self.covered = covered;
            if let Some(session) = &mut self.session {
                session.set_covered_bottom(covered);
            }
        }
        let heading = shown.then(|| self.heading(cx));
        let legend = shown.then(|| self.legend(cx)).flatten();
        let controls = shown.then(|| self.controls(window, cx));
        // What the controls are read on: the picture darkened towards the bottom.
        let foot = shown.then(|| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(sized(CONTROLS_HEIGHT + 150.))
                .bg(parts::scrim(
                    Edge::Bottom,
                    rgba(theme::SCRIM_PLAYER),
                    rgba(theme::SCRIM_PLAYER_END),
                ))
                // Darker again behind the controls themselves: a sky or snow in the
                // picture must not take the times and the line with it.
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(sized(CONTROLS_HEIGHT + 40.))
                        .bg(parts::scrim(
                            Edge::Bottom,
                            rgba(theme::SCRIM_PLAYER),
                            rgba(theme::SCRIM_PLAYER_END),
                        )),
                )
        });
        // An open list stands over the controls' right end, as high as the window lets it;
        // in a window too low for that it covers them.
        let times = crate::size::times(window);
        let wide = f32::from(window.viewport_size().width) / times - 2. * LIST_EDGE;
        let high = f32::from(window.viewport_size().height) / times;
        let room = if high - CONTROLS_HEIGHT - LIST_EDGE >= LIST_ROOM {
            (wide, high - CONTROLS_HEIGHT - LIST_EDGE, CONTROLS_HEIGHT)
        } else {
            (wide, high - 2. * LIST_EDGE, LIST_EDGE)
        };
        let menu = self.menu.map(|menu| self.open_menu(menu, room, cx));
        // An open list is in the same place and was asked for.
        let next = self.next_up().filter(|_| menu.is_none());
        let next = next.map(|(title, seconds)| self.next_card(title, seconds, cx));
        let skip = self.skippable();
        let skip_card = skip.map(|segment| self.skip_card(segment, cx));
        // What a key or a wheel just did, in the middle of the picture for a moment: clear
        // of what is said along the top and of the bar, in a small window too.
        let said = self.said.clone().map(|said| {
            div()
                .debug_selector(|| "said".to_owned())
                .px(sized(16.))
                .py(sized(8.))
                .rounded(sized(12.))
                .bg(rgba(theme::OVER))
                .text_color(rgb(theme::TEXT))
                .text_size(sized(18.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(said)
        });
        // Something that turns while there is nothing to see yet, or no more for now.
        let state = self.session.as_ref().map(PlaybackSession::state);
        let waiting = state.is_some_and(|state| match state.status {
            Status::Loading => true,
            Status::Loaded => state.buffering,
            Status::Idle => false,
        });
        let turning = (waiting && self.problem.is_none()).then(|| {
            // The mark that plays, its blocks lit one column after another.
            div()
                .debug_selector(|| "turning".to_owned())
                .p(sized(18.))
                .rounded(sized(18.))
                .bg(rgba(theme::OVER_THIN))
                .child(parts::waiting(Mark::Blit, 44.))
        });
        let middle = (said.is_some() || turning.is_some()).then(|| {
            div()
                .absolute()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(sized(12.))
                .children(turning)
                .children(said)
        });
        // What the pointer does on the picture is heard by an element in front of it, all
        // over it. On a Mac the picture is a view of the system's inside the window
        // (`gpui::NativeView`), which keeps the pointer from whatever is behind it: heard
        // by the element all of this is in, a click on the picture did nothing there, nor
        // a wheel, nor did moving the pointer bring the controls.
        let over_picture = div()
            .id("over-picture")
            .absolute()
            .inset_0()
            // A pointer's button for going back is the key for it.
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                |_, window, cx| window.dispatch_action(Box::new(keys::Back), cx),
            )
            // A finger does not move over the picture: it touches it, below.
            .on_mouse_move(cx.listener(|this, _, window, cx| {
                if !window.last_input_was_touch() {
                    this.wake(cx);
                }
            }))
            .on_hover(cx.listener(|this, on: &bool, _, _| this.on_picture = *on))
            .on_scroll(cx.listener(|this, event, _, cx| this.wheel(event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    // With a list open, a click beside it only closes it.
                    if this.menu.take().is_some() {
                        return cx.notify();
                    }
                    // A finger on the picture brings the controls, and puts them away:
                    // it cannot come over them as a pointer does, and what pauses is
                    // among them, as in the players people know on a phone.
                    if window.last_input_was_touch() {
                        if this.idle {
                            this.wake(cx);
                        } else {
                            (this.idle, this.hide) = (true, None);
                        }
                        return cx.notify();
                    }
                    // A double click is two clicks, so the pause it toggled is back where it was.
                    if event.click_count == 2 {
                        this.toggle_fullscreen(window, cx);
                    }
                    this.press(PlaybackCommand::TogglePause, cx);
                }),
            );
        let picture = self.picture.as_ref();
        // Where the picture is below the window, the window paints nothing over it.
        let see_through = picture.is_some_and(Picture::shows_through_the_window);
        div()
            .id("player")
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .key_context(if self.menu.is_some() {
                keys::LIST_CONTEXT
            } else if self.bar_at.is_some() {
                keys::BAR_CONTEXT
            } else if skip.is_some() {
                keys::SKIP_CONTEXT
            } else {
                keys::CONTEXT
            })
            .on_action(cx.listener(|this, _: &keys::AudioList, _, cx| {
                this.toggle_menu(Menu::Tracks(TrackKind::Audio), cx);
            }))
            .on_action(cx.listener(|this, _: &keys::SubtitlesList, _, cx| {
                this.toggle_menu(Menu::Tracks(TrackKind::Subtitle), cx);
            }))
            .on_action(cx.listener(|this, _: &keys::QualityList, _, cx| {
                this.toggle_menu(Menu::Quality, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::GroupList, _, cx| {
                this.toggle_menu(Menu::Company, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::ListUp, _, cx| this.menu_move(false, cx)))
            .on_action(cx.listener(|this, _: &keys::ListDown, _, cx| this.menu_move(true, cx)))
            .on_action(cx.listener(|this, _: &keys::ListPick, window, cx| {
                this.menu_pick_row(window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::ListLess, _, cx| this.menu_step(false, cx)))
            .on_action(cx.listener(|this, _: &keys::ListMore, _, cx| this.menu_step(true, cx)))
            .on_action(cx.listener(|this, _: &keys::Skip, _, cx| this.skip(cx)))
            .on_action(cx.listener(|this, _: &keys::TogglePause, _, cx| {
                this.press(PlaybackCommand::TogglePause, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::StepBack, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &keys::StepForward, _, cx| this.step(true, cx)))
            // Where the device has keys of its own for how loud it is, up and down are
            // the way onto the bar: a remote control has no other.
            .on_action(cx.listener(|this, _: &keys::VolumeUp, _, cx| {
                if platform::own_volume() {
                    this.onto_bar(cx);
                } else {
                    this.change_volume(1., CommandSource::LocalUi, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::VolumeDown, _, cx| {
                if platform::own_volume() {
                    this.onto_bar(cx);
                } else {
                    this.change_volume(-1., CommandSource::LocalUi, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::ToBar, _, cx| this.onto_bar(cx)))
            .on_action(cx.listener(|this, _: &keys::BarLeft, _, cx| this.bar_move(false, cx)))
            .on_action(cx.listener(|this, _: &keys::BarRight, _, cx| this.bar_move(true, cx)))
            .on_action(cx.listener(|this, _: &keys::BarPress, window, cx| {
                if let Some(button) = this.bar_on() {
                    this.bar_press(button, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::BarLeave, _, cx| {
                this.bar_at = None;
                this.wake(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &keys::ToggleMute, _, cx| {
                this.toggle_mute(CommandSource::LocalUi, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::Slower, _, cx| this.speed_step(false, cx)))
            .on_action(cx.listener(|this, _: &keys::Faster, _, cx| this.speed_step(true, cx)))
            .on_action(cx.listener(|this, _: &keys::ToggleFullscreen, window, cx| {
                this.toggle_fullscreen(window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::ToggleMini, window, cx| {
                this.toggle_mini(window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::NextItem, _, cx| {
                this.press(PlaybackCommand::Next, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::PreviousItem, _, cx| {
                this.press(PlaybackCommand::Previous, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::NextAudio, window, cx| {
                this.next_track(TrackKind::Audio, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::NextSubtitles, window, cx| {
                this.next_track(TrackKind::Subtitle, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::NextQuality, _, cx| {
                this.next_quality(cx);
            }))
            .on_action(cx.listener(|this, _: &crate::legend::ShowKeys, _, cx| {
                crate::legend::toggle_keys(cx);
                // With the controls, which it is beside.
                this.wake(cx);
            }))
            .on_action(cx.listener(|this, _: &keys::Back, window, cx| {
                if this.menu_back(cx) {
                    // To the list it was got to from, or closed.
                } else if this.next_up().is_some() {
                    this.stay(cx);
                } else if picture::is_fullscreen(window) {
                    picture::toggle_fullscreen(window);
                } else if this.options.can_go_back {
                    cx.emit(Back);
                }
            }))
            .when(!see_through, |root| root.bg(gpui::black()))
            .children(picture.and_then(Picture::element))
            // Drawn after the video and above it: the controls are GPUI's.
            .child(over_picture)
            .children(middle)
            .children(heading)
            .children(foot)
            .children(controls)
            .children(legend)
            .children(next)
            .children(skip_card)
            .children(menu)
    }
}

/// What the system asked the program to open and nobody has taken yet ([`opened`]).
struct ToOpen(Option<mpsc::UnboundedReceiver<String>>);

impl gpui::Global for ToOpen {}

/// What the system asks the program to open, as it starts and while it runs: the addresses
/// of files somebody opened with it, on macOS from the Finder. For the one who takes it
/// first; `None` after that.
pub fn opened(cx: &mut App) -> Option<mpsc::UnboundedReceiver<String>> {
    cx.try_global::<ToOpen>()?;
    cx.global_mut::<ToOpen>().0.take()
}

gpui::actions!(
    blit_app,
    [
        /// Ends the program.
        Quit,
        /// Closes the window, which ends the program too: it has the one.
        CloseWindow
    ]
);

/// The program's menu bar, where a Mac has one and its users look for what a program can
/// do: under the program's `name` what is in `own`, where its settings are looked for, and
/// the way out of it, and after that the menus in `more`. The keys beside the entries are
/// the ones bound to their actions.
pub fn menu_bar(name: &'static str, own: Vec<gpui::MenuItem>, more: Vec<gpui::Menu>, cx: &mut App) {
    use gpui::{Menu, MenuItem};
    let quit = MenuItem::action(format!("Quit {name}"), Quit);
    let apart = (!own.is_empty()).then(MenuItem::separator);
    let program = Menu::new(name).items(own.into_iter().chain(apart).chain([quit]));
    let window = Menu::new("Window").items([MenuItem::action("Close", CloseWindow)]);
    let help = Menu::new("Help").items([MenuItem::action(
        "Keyboard Shortcuts",
        crate::legend::ShowKeys,
    )]);
    cx.set_menus(std::iter::once(program).chain(more).chain([window, help]));
}

/// Opens the program's window with the view `root` makes in it. `name` is the window's title.
/// `identifier` is what a desktop knows the program by (docs/decisions/0007): a Linux
/// desktop finds the program's entry by it, with its name and icon, for the window.
/// Returns when the program is to end, if the platform lets it return at all.
pub fn run<V: Render>(
    name: &'static str,
    identifier: &'static str,
    root: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    #[cfg(not(target_arch = "wasm32"))]
    let application = gpui_platform::application();
    // What `application()` makes for a page, but for one say: the page's fonts have no
    // Chinese, Japanese or Korean, and the browser is let to draw those with its own. It
    // draws nothing else that way but emoji, so other writing they lack shows as boxes.
    #[cfg(target_arch = "wasm32")]
    let application = gpui::Application::with_platform(std::rc::Rc::new(
        gpui_web::WebPlatform::new_with_backend_and_font_fallback(
            true,
            gpui_web::WebBackendPreference::Auto,
            gpui_web::CanvasFontFallback::EmojiAndCjk,
        ),
    ));
    let application = application.with_assets(Icons);
    // Asked before there is a window, when the program is started by opening a file.
    let (asked, to_open) = mpsc::unbounded();
    application.on_open_urls(move |addresses| {
        for address in addresses {
            let _ = asked.unbounded_send(address);
        }
    });
    application.run(move |cx: &mut App| {
        cx.set_global(ToOpen(Some(to_open)));
        keys::bind(cx);
        // The keys every program on the system leaves and closes by. Windows has its own
        // for both, which never get here.
        let (quit, close) = if cfg!(target_os = "macos") {
            ("cmd-q", "cmd-w")
        } else {
            ("ctrl-q", "ctrl-w")
        };
        cx.bind_keys([
            gpui::KeyBinding::new(quit, Quit, None),
            gpui::KeyBinding::new(close, CloseWindow, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &CloseWindow, cx| {
            if let Some(window) = cx.active_window() {
                window
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            }
        });
        menu_bar(name, Vec::new(), Vec::new(), cx);
        // A key of a keyboard ends what a controller began: the lines that say what to
        // press say it in keys again.
        cx.observe_keystrokes(|_, window, cx| pad::key_pressed(window, cx))
            .detach();
        // What the programs write in comes with them (`theme::FONT`): three weights of
        // it, and a narrow and a wide cut for names.
        let mut fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
            include_bytes!("../fonts/Archivo-Regular.ttf")
                .as_slice()
                .into(),
            include_bytes!("../fonts/Archivo-SemiBold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../fonts/Archivo-Bold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../fonts/ArchivoExtraCondensed-ExtraBold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../fonts/ArchivoSemiExpanded-ExtraBold.ttf")
                .as_slice()
                .into(),
        ];
        // A page has no way to the system's fonts for what that one has no letter for: it
        // brings one with more writings in it, and one of the few signs printed that
        // neither has (`fonts/make_signs.py`).
        if cfg!(target_arch = "wasm32") {
            fonts.push(
                include_bytes!("../fonts/IBMPlexSans-Regular.ttf")
                    .as_slice()
                    .into(),
            );
            fonts.push(include_bytes!("../fonts/BlitSigns.ttf").as_slice().into());
        }
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            log::error!("the programs' fonts could not be taken in: {error}");
        }
        parts::watch_back(cx);
        // `BLIT_WINDOW=1920x1080` opens the window another size, for a scripted run to look
        // at what a television shows, or a narrow window.
        let asked = std::env::var("BLIT_WINDOW").ok().and_then(|asked| {
            let (wide, high) = asked.split_once('x')?;
            Some((wide.parse::<f32>().ok()?, high.parse::<f32>().ok()?))
        });
        let (wide, high) = asked.unwrap_or((960., 540.));
        let bounds = Bounds {
            origin: point(px(80.), px(80.)),
            size: size(px(wide), px(high)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // No smaller than something can still be found in: the small window of the
            // player is above this.
            window_min_size: Some(size(px(SMALLEST.0), px(SMALLEST.1))),
            titlebar: Some(TitlebarOptions {
                title: Some(name.into()),
                ..Default::default()
            }),
            app_id: Some(identifier.to_owned()),
            window_background: if TRANSPARENT_WINDOW {
                WindowBackgroundAppearance::Transparent
            } else {
                WindowBackgroundAppearance::Opaque
            },
            ..Default::default()
        };
        // Closing the window ends the program.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = cx.open_window(options, |window, cx| {
            // On a Mac, asked by the system whether the window may close, the program
            // closes it itself and says no. A window the system closes is told afterwards
            // that it is no longer in front, when GPUI no longer has it, and GPUI logs that
            // as an error (its `MacWindow::drop` forgets `activate_callback`, as it does
            // not forget `visibility_callback`). One the program removes is told nothing.
            // Elsewhere the system's way is left alone: nothing is wrong with it there.
            if cfg!(target_os = "macos") {
                window.on_window_should_close(cx, |window, _| {
                    window.remove_window();
                    false
                });
            }
            cx.new(|cx| root(window, cx))
        });
        match opened {
            Ok(window) => {
                // What controllers press goes to the window as keys, while it is the window in
                // front (`pad::InFront`).
                let mut presses = pad::listen_in(cx);
                let front = std::rc::Rc::new(std::cell::RefCell::new(pad::InFront::default()));
                // Told when the window comes to the front, not only asked when something is
                // pressed: it may have come and gone in between.
                let told = std::rc::Rc::clone(&front);
                window
                    .update(cx, |_, window, cx| {
                        cx.observe_window_activation(window, move |_, window, _| {
                            told.borrow_mut().takes(window.is_window_active());
                        })
                        .detach();
                    })
                    .ok();
                let window = gpui::AnyWindowHandle::from(window);
                cx.spawn(async move |cx| {
                    while let Some(press) = presses.next().await {
                        if !pad::deliver(press, window, &front, cx) {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(error) => {
                log::error!("could not open a window: {error}");
                cx.quit();
            }
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::Pending;
    use domain::{MediaKind, QueueItem, Thumbnails};
    use gpui::{Modifiers, Pixels, Point, TestAppContext, VisualTestContext};
    use player::reporting::ReportKind;
    use player::{
        LoadRequest,
        fake::{Call, FAKE_DURATION, FakeHandle, FakePlayer, fake_url},
    };
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    /// This many videos, "Item 1" and so on, each of which the fake player takes three minutes
    /// to play.
    struct Items(usize);

    impl Source for Items {
        fn open(&mut self) -> Pending<Opened> {
            let items = (1..=self.0)
                .map(|n| {
                    QueueItem::new(
                        format!("item-{n}").as_str(),
                        MediaKind::Video,
                        format!("Item {n}"),
                    )
                })
                .collect();
            Box::pin(async { Ok(Opened { items, start: 0 }) })
        }

        fn locate(&mut self, item: &ItemId, _: &PlayerCapabilities) -> Pending<Located> {
            let request = LoadRequest::new(fake_url(item), MediaKind::Video);
            Box::pin(async {
                Ok(Located {
                    request,
                    note: None,
                    previews: None,
                    segments: Vec::new(),
                })
            })
        }
    }

    /// One video with small pictures of its moments, six to a sheet. Notes which sheets were
    /// asked for; the second of them cannot be had.
    struct Pictured {
        asked: Rc<RefCell<Vec<u32>>>,
    }

    impl Source for Pictured {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn locate(&mut self, item: &ItemId, _: &PlayerCapabilities) -> Pending<Located> {
            let request = LoadRequest::new(fake_url(item), MediaKind::Video);
            let asked = self.asked.clone();
            let previews = Previews {
                // Eighteen, for the three minutes the fake player takes.
                thumbnails: Thumbnails {
                    every: Duration::from_secs(10),
                    count: 18,
                    width: 320,
                    height: 180,
                    columns: 3,
                    rows: 2,
                },
                sheet: Rc::new(move |sheet| {
                    asked.borrow_mut().push(sheet);
                    Box::pin(async move {
                        if sheet == 1 {
                            Err("no such sheet".to_owned())
                        } else {
                            Ok(b"not a picture".to_vec())
                        }
                    })
                }),
            };
            Box::pin(async {
                Ok(Located {
                    request,
                    note: None,
                    previews: Some(previews),
                    segments: Vec::new(),
                })
            })
        }
    }

    /// A window that plays one item on a fake player.
    fn playing(
        cx: &mut TestAppContext,
    ) -> (Entity<PlayerView>, FakeHandle, &mut VisualTestContext) {
        playing_with(PlayerOptions::default(), cx)
    }

    fn playing_with(
        options: PlayerOptions,
        cx: &mut TestAppContext,
    ) -> (Entity<PlayerView>, FakeHandle, &mut VisualTestContext) {
        playing_items(1, options, cx)
    }

    fn playing_items(
        count: usize,
        options: PlayerOptions,
        cx: &mut TestAppContext,
    ) -> (Entity<PlayerView>, FakeHandle, &mut VisualTestContext) {
        playing_from(Box::new(Items(count)), options, cx)
    }

    /// One video that comes in three qualities. It notes which was picked and what it is
    /// told about its playback.
    struct Graded {
        picked: Rc<Cell<usize>>,
        told: Rc<RefCell<Vec<ReportKind>>>,
    }

    impl Source for Graded {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn locate(&mut self, item: &ItemId, can: &PlayerCapabilities) -> Pending<Located> {
            let located = Items(1).locate(item, can);
            Box::pin(async move {
                let mut located = located.await?;
                located.note = Some("as it is".to_owned());
                Ok(located)
            })
        }

        fn qualities(&self) -> Vec<Quality> {
            (0..3)
                .map(|index| Quality {
                    name: format!("Quality {index}"),
                    detail: None,
                    on: index == self.picked.get(),
                })
                .collect()
        }

        fn set_quality(&mut self, index: usize) {
            self.picked.set(index);
        }

        fn report(&mut self, _: &ItemId, report: Report) {
            self.told.borrow_mut().push(report.kind);
        }
    }

    /// One video of three minutes of which the source knows an intro (0:05 to 0:30), a recap
    /// (1:00 to 1:10) and the credits (2:30 to the end).
    struct Segmented {
        unasked: bool,
    }

    impl Source for Segmented {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn skips_unasked(&self) -> bool {
            self.unasked
        }

        fn locate(&mut self, item: &ItemId, _: &PlayerCapabilities) -> Pending<Located> {
            let request = LoadRequest::new(fake_url(item), MediaKind::Video);
            let segment = |kind, from, to| Segment {
                kind,
                start: Duration::from_secs(from),
                end: Duration::from_secs(to),
            };
            let segments = vec![
                segment(SegmentKind::Intro, 5, 30),
                segment(SegmentKind::Recap, 60, 70),
                segment(SegmentKind::Outro, 150, 180),
            ];
            Box::pin(async {
                Ok(Located {
                    request,
                    note: None,
                    previews: None,
                    segments,
                })
            })
        }
    }

    #[gpui::test]
    fn a_stretch_the_source_knows_of_is_offered_to_skip_while_it_plays(cx: &mut TestAppContext) {
        let source = Box::new(Segmented { unasked: false });
        let (view, handle, cx) = playing_from(source, PlayerOptions::default(), cx);
        let accept = |cx: &mut VisualTestContext| {
            let press = pad::Press {
                button: pad::Button::Accept,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        let play_on = |seconds, cx: &mut VisualTestContext| {
            handle.advance_time(Duration::from_secs(seconds), Instant::now());
            hear(&view, &handle, cx);
            handle.clear_calls();
        };
        let offered = |cx: &mut VisualTestContext| {
            let skip = view.read_with(cx, |this, _| this.skippable());
            assert_eq!(skip.is_some(), cx.debug_bounds("skip").is_some());
            skip.map(|segment| segment.kind)
        };

        // Before the intro there is nothing to skip: enter pauses, as accept does.
        assert_eq!(offered(cx), None);
        // A card names no key, and a controller's button once one is used.
        let named = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| crate::legend::press(pad::Button::Accept, cx).is_some())
        };
        assert!(!named(cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(handle.calls(), [Call::SetPaused(true)]);
        cx.simulate_keystrokes("enter");
        handle.clear_calls();
        accept(cx);
        assert!(named(cx));
        assert_eq!(handle.calls(), [Call::SetPaused(true)]);
        accept(cx);
        hear(&view, &handle, cx);

        // In it, accept skips to its end instead, and the card goes.
        play_on(6, cx);
        assert_eq!(offered(cx), Some(SegmentKind::Intro));
        let legend = cx.update(|_, cx| pad::legend(&keys::PAD_SKIP_LEGEND, cx));
        assert_eq!(legend.as_deref(), Some("A skip   Menu pause"));
        accept(cx);
        assert_eq!(handle.calls(), [Call::Seek(Duration::from_secs(30))]);
        hear(&view, &handle, cx);
        assert_eq!(offered(cx), None);

        // A click on the card does the same.
        play_on(31, cx);
        assert_eq!(offered(cx), Some(SegmentKind::Recap));
        let at = cx.debug_bounds("skip").unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(handle.calls(), [Call::Seek(Duration::from_secs(70))]);
        hear(&view, &handle, cx);

        // And enter. With a list open the card is out of the way, and enter is the list's.
        play_on(85, cx);
        assert_eq!(offered(cx), Some(SegmentKind::Outro));
        view.update(cx, |this, cx| {
            this.menu = Some(Menu::Quality);
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(offered(cx), None);
        cx.simulate_keystrokes("escape");
        cx.simulate_keystrokes("enter");
        assert_eq!(handle.calls(), [Call::Seek(Duration::from_secs(180))]);
    }

    #[gpui::test]
    fn a_stretch_is_skipped_unasked_where_the_source_says_so_but_once(cx: &mut TestAppContext) {
        let source = Box::new(Segmented { unasked: true });
        let (view, handle, cx) = playing_from(source, PlayerOptions::default(), cx);
        let seeks = |handle: &FakeHandle| -> Vec<Call> {
            let calls = handle.calls().into_iter();
            calls.filter(|call| matches!(call, Call::Seek(_))).collect()
        };
        // Before the intro nothing happens; as it begins, it is left behind.
        handle.advance_time(Duration::from_secs(3), Instant::now());
        hear(&view, &handle, cx);
        assert_eq!(seeks(&handle), []);
        handle.advance_time(Duration::from_secs(3), Instant::now());
        hear(&view, &handle, cx);
        assert_eq!(seeks(&handle), [Call::Seek(Duration::from_secs(30))]);
        assert!(cx.debug_bounds("skip").is_none());
        handle.clear_calls();

        // Whoever goes back into it sees it, and is offered the card as ever.
        view.update(cx, |this, cx| {
            this.press(PlaybackCommand::Seek(Duration::from_secs(10)), cx);
        });
        hear(&view, &handle, cx);
        handle.advance_time(Duration::from_secs(1), Instant::now());
        hear(&view, &handle, cx);
        assert_eq!(seeks(&handle), [Call::Seek(Duration::from_secs(10))]);
        assert!(cx.debug_bounds("skip").is_some());

        // The next one is skipped again.
        handle.clear_calls();
        handle.advance_time(Duration::from_secs(50), Instant::now());
        hear(&view, &handle, cx);
        assert_eq!(seeks(&handle), [Call::Seek(Duration::from_secs(70))]);
    }

    /// One video, and what was chosen about handing its sound on undecoded.
    struct Keeps(Rc<Cell<bool>>);

    impl Source for Keeps {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn locate(&mut self, item: &ItemId, can: &PlayerCapabilities) -> Pending<Located> {
            Items(1).locate(item, can)
        }

        fn passthrough(&self) -> bool {
            self.0.get()
        }

        fn set_passthrough(&mut self, on: bool) {
            self.0.set(on);
        }
    }

    #[gpui::test]
    fn sound_is_passed_through_from_the_options_and_the_source_keeps_that(cx: &mut TestAppContext) {
        let kept = Rc::new(Cell::new(false));
        let source = Box::new(Keeps(kept.clone()));
        let (view, handle, cx) = playing_from(source, PlayerOptions::default(), cx);
        let title = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.status_line());
        // A player that cannot: the options have no row for it.
        let row = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                let rows = this.menu_entries(Menu::Quality);
                rows.iter()
                    .position(|row| row.pick == MenuPick::Passthrough)
            })
        };
        assert_eq!(row(cx), None);

        // One that can: a switch among the options, and no list of audio for one track.
        // By controller.
        handle.let_pass_through();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("audio"), None);
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        press(pad::Button::Select, cx);
        for _ in 0..row(cx).unwrap() {
            press(pad::Button::Down, cx);
        }
        assert!(cx.debug_bounds("passthrough").is_some());
        press(pad::Button::Accept, cx);
        assert_eq!(handle.calls(), [Call::SetPassthrough(true)]);
        assert!(kept.get());
        // Asked for is not yet done: the title says it when the player does.
        assert!(!title(cx).contains("passed through"));
        handle.emit(PlayerEvent::AudioPassedThrough(true));
        hear(&view, &handle, cx);
        assert!(title(cx).ends_with("sound passed through"), "{}", title(cx));
        handle.clear_calls();

        // With tracks to choose from, their list has the tracks and nothing else: the
        // switch stays where it was, and the list of options stays open for it. By the keys.
        cx.simulate_keystrokes("escape");
        handle.emit(offers(1, None));
        hear(&view, &handle, cx);
        cx.simulate_keystrokes("shift-a");
        assert!(cx.debug_bounds("track-2").is_some());
        assert_eq!(cx.debug_bounds("passthrough"), None);
        cx.simulate_keystrokes("escape shift-q");
        for _ in 0..row(cx).unwrap() {
            cx.simulate_keystrokes("down");
        }
        cx.simulate_keystrokes("enter escape");
        assert_eq!(handle.calls(), [Call::SetPassthrough(false)]);
        assert!(!kept.get());
        handle.clear_calls();
        cx.simulate_keystrokes("a a");
        assert_eq!(
            handle.calls(),
            [
                Call::SelectTrack(TrackKind::Audio, Some(TrackId(2))),
                Call::SelectTrack(TrackKind::Audio, Some(TrackId(1)))
            ]
        );
    }

    #[gpui::test]
    fn what_was_chosen_about_passing_sound_through_holds_from_the_start(cx: &mut TestAppContext) {
        let (player, handle) = FakePlayer::with_handle();
        cx.add_window_view(|window, cx| {
            let source = Box::new(Keeps(Rc::new(Cell::new(true))));
            let options = PlayerOptions::default();
            PlayerView::with_player(Box::new(player), source, options, window, cx)
        });
        assert_eq!(handle.calls().first(), Some(&Call::SetPassthrough(true)));
    }

    #[gpui::test]
    fn the_window_goes_small_above_the_others_and_back(cx: &mut TestAppContext) {
        let (view, _handle, cx) = playing(cx);
        let size = |cx: &mut VisualTestContext| cx.update(|window, _| window.bounds().size);
        let press = |button, cx: &mut VisualTestContext| {
            let kind = pad::Kind::Xbox;
            cx.update(|window, cx| pad::press(pad::Press { button, kind }, window, cx));
            cx.run_until_parked();
        };
        // A window of a test is not told that it was resized, as a real one is.
        let told = |cx: &mut VisualTestContext| {
            let now = size(cx);
            cx.simulate_resize(now);
            cx.run_until_parked();
        };
        let before = size(cx);
        assert!(f32::from(before.width) > MINI_WIDTH);

        // Where the platform has no way, the key does nothing and no list is for it.
        cx.simulate_keystrokes("t");
        assert_eq!(size(cx), before);
        press(pad::Button::Select, cx);
        assert_eq!(cx.debug_bounds("mini"), None);
        press(pad::Button::Back, cx);

        // Where it has: by the key, small in the shape it had, and back.
        view.update(cx, |this, cx| {
            this.can_mini = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("t");
        let small = size(cx);
        assert_eq!(f32::from(small.width), MINI_WIDTH);
        let shape = |size: gpui::Size<Pixels>| f32::from(size.width) / f32::from(size.height);
        assert!((shape(small) - shape(before)).abs() < 0.01);
        assert!(view.read_with(cx, |this, _| this.mini.is_some()));
        // It leaves the seek bar the room of the sound's button.
        told(cx);
        assert_eq!(cx.debug_bounds("mute"), None);
        assert!(cx.debug_bounds("fullscreen").is_some());
        cx.simulate_keystrokes("t");
        assert_eq!(size(cx), before);
        told(cx);
        assert!(cx.debug_bounds("mute").is_some());
        // So does any window as narrow, whatever made it so.
        cx.simulate_resize(gpui::size(px(NARROW - 1.), px(300.)));
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("mute"), None);
        assert!(cx.debug_bounds("fullscreen").is_some());
        cx.simulate_resize(before);
        cx.run_until_parked();
        assert!(cx.debug_bounds("mute").is_some());

        // By a controller: a row of the list of options, after how fast it plays. The same
        // row puts it back: the options open on their first row, whatever is on in them.
        press(pad::Button::Select, cx);
        assert!(cx.debug_bounds("mini").is_some());
        press(pad::Button::Down, cx);
        press(pad::Button::Accept, cx);
        assert_eq!(size(cx), small);
        assert_eq!(cx.debug_bounds("mini"), None, "the list closes");
        press(pad::Button::Select, cx);
        press(pad::Button::Down, cx);
        press(pad::Button::Accept, cx);
        assert_eq!(size(cx), before);

        // Full screen takes a small window as it was before, and has no such row.
        cx.simulate_keystrokes("t");
        assert_eq!(size(cx), small);
        cx.simulate_keystrokes("f");
        assert!(cx.update(|window, _| picture::is_fullscreen(window)));
        assert!(view.read_with(cx, |this, _| this.mini.is_none()));
        assert_eq!(size(cx), before);
        cx.simulate_keystrokes("t");
        assert_eq!(size(cx), before);
        press(pad::Button::Select, cx);
        assert_eq!(cx.debug_bounds("mini"), None);
    }

    #[gpui::test]
    fn a_quality_is_picked_and_playback_goes_on_from_where_it_was(cx: &mut TestAppContext) {
        let (picked, told) = (Rc::new(Cell::new(0)), Rc::default());
        let source = Graded {
            picked: picked.clone(),
            told: Rc::clone(&told),
        };
        let (view, handle, cx) = playing_from(Box::new(source), PlayerOptions::default(), cx);
        let click = |on: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(on).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
        };
        // A minute in.
        handle.advance_time(Duration::from_secs(60), Instant::now());
        hear(&view, &handle, cx);
        handle.clear_calls();

        // How it comes is said with the qualities, not under the name.
        assert_eq!(view.read_with(cx, |this, _| this.status()), "");
        assert_eq!(cx.debug_bounds("delivery"), None);
        // The options have a row for the quality, which says the one in use and leads to
        // the list of them all.
        click("quality", cx);
        assert_eq!(cx.debug_bounds("quality-0"), None);
        click("qualities", cx);
        assert!(cx.debug_bounds("quality-0").is_some() && cx.debug_bounds("quality-2").is_some());
        assert!(cx.debug_bounds("delivery").is_some());
        // Back from it is the options again, on that row; back from those closes.
        cx.simulate_keystrokes("escape");
        assert!(cx.debug_bounds("qualities").is_some() && cx.debug_bounds("quality-0").is_none());
        assert_eq!(view.read_with(cx, |this, _| this.menu_row), 0);
        click("qualities", cx);
        let back = cx.debug_bounds("menu-back").unwrap().center();
        cx.simulate_click(back, Modifiers::none());
        assert!(cx.debug_bounds("qualities").is_some());
        click("qualities", cx);
        click("quality-2", cx);
        hear(&view, &handle, cx);
        assert_eq!(picked.get(), 2);
        assert_eq!(cx.debug_bounds("quality-2"), None, "the list closes");
        // The item is located again and goes on from where it was.
        let mut again = LoadRequest::new(fake_url(&ItemId::from("item-1")), MediaKind::Video);
        again.start = Duration::from_secs(60);
        assert_eq!(handle.calls(), [Call::Load(again.clone())]);
        // To the source that is one playback over and another begun.
        assert_eq!(
            *told.borrow(),
            [
                ReportKind::Started,
                ReportKind::Stopped,
                ReportKind::Started
            ]
        );

        // A name in two lines is what it is of and which of that: the second stands under
        // the first, and elsewhere they are one line.
        view.update(cx, |this, _| {
            this.title = "A show\nS1:E2 · Second".to_owned()
        });
        assert_eq!(
            view.read_with(cx, |this, _| this.status()),
            "S1:E2 · Second"
        );
        let line = view.read_with(cx, |this, _| this.title_line());
        assert_eq!(line, "A show · S1:E2 · Second");
        view.update(cx, |this, _| this.title = "Item 1".to_owned());

        // The key goes to the next one, around to the first. Pressed twice before anything
        // is located, the item is still to go on from where it was, and plays once.
        handle.clear_calls();
        cx.simulate_keystrokes("q q");
        hear(&view, &handle, cx);
        assert_eq!(picked.get(), 1);
        assert_eq!(handle.calls(), [Call::Load(again)]);
    }

    /// One video that comes with either of two languages of audio, one at a time, as a
    /// conversion does. It notes which was picked.
    struct Dubbed(Rc<Cell<usize>>);

    impl Source for Dubbed {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn locate(&mut self, item: &ItemId, can: &PlayerCapabilities) -> Pending<Located> {
            Items(1).locate(item, can)
        }

        fn audio(&self, _: &ItemId) -> Vec<Quality> {
            let languages = ["English", "Portuguese"].into_iter().enumerate();
            languages
                .map(|(index, name)| Quality {
                    name: name.to_owned(),
                    detail: None,
                    on: index == self.0.get(),
                })
                .collect()
        }

        fn set_audio(&mut self, _: &ItemId, index: usize) {
            self.0.set(index);
        }

        /// Its audio is numbered from 1; its subtitles as the player's tracks, up to 5.
        fn numbered(&self, _: &ItemId, kind: TrackKind, number: i32) -> Option<Numbered> {
            match kind {
                TrackKind::Audio => {
                    let at = usize::try_from(number - 1).ok();
                    at.filter(|at| *at < 2).map(Numbered::Audio)
                }
                _ => (number < 5).then(|| Numbered::Track(TrackId(number.into()))),
            }
        }
    }

    #[gpui::test]
    fn the_sources_audio_is_picked_where_what_plays_has_one_track(cx: &mut TestAppContext) {
        let on = Rc::new(Cell::new(0));
        let source = Box::new(Dubbed(on.clone()));
        let (view, handle, cx) = playing_from(source, PlayerOptions::default(), cx);
        let click = |on: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(on).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
        };
        handle.advance_time(Duration::from_secs(60), Instant::now());
        hear(&view, &handle, cx);
        handle.clear_calls();

        // The list is the source's: what it offers, the one in use on.
        click("audio", cx);
        assert!(cx.debug_bounds("audio-0").is_some() && cx.debug_bounds("audio-1").is_some());
        click("audio-1", cx);
        hear(&view, &handle, cx);
        assert_eq!(on.get(), 1);
        assert_eq!(cx.debug_bounds("audio-1"), None, "the list closes");
        // The item is located again and goes on from where it was.
        let mut again = LoadRequest::new(fake_url(&ItemId::from("item-1")), MediaKind::Video);
        again.start = Duration::from_secs(60);
        assert_eq!(handle.calls(), [Call::Load(again.clone())]);
        // The key goes to the next, and round.
        handle.clear_calls();
        cx.simulate_keystrokes("a");
        hear(&view, &handle, cx);
        assert_eq!(on.get(), 0);
        assert_eq!(handle.calls(), [Call::Load(again.clone())]);

        // With two audio tracks inside what plays, the choice is the player's again.
        handle.emit(offers(1, None));
        hear(&view, &handle, cx);
        handle.clear_calls();
        cx.simulate_keystrokes("a");
        let second = Call::SelectTrack(TrackKind::Audio, Some(TrackId(2)));
        assert_eq!(handle.calls(), [second]);
        assert_eq!(on.get(), 0);

        // Asked for from elsewhere by the source's own numbers: the source says what each
        // is. A track of the player's is switched to, no number is no subtitles, a number
        // the source does not know asks for nothing, and its own audio is its to deliver.
        handle.clear_calls();
        let ask = |kind, number, cx: &mut VisualTestContext| {
            view.update(cx, |this, cx| {
                this.request(
                    Request::Track(kind, number),
                    CommandSource::RemoteSession,
                    cx,
                );
            });
        };
        ask(TrackKind::Subtitle, Some(1), cx);
        ask(TrackKind::Subtitle, None, cx);
        ask(TrackKind::Subtitle, Some(9), cx);
        ask(TrackKind::Audio, Some(9), cx);
        ask(TrackKind::Audio, None, cx);
        ask(TrackKind::Audio, Some(2), cx);
        hear(&view, &handle, cx);
        assert_eq!(on.get(), 1);
        assert_eq!(
            handle.calls(),
            [
                Call::SelectTrack(TrackKind::Subtitle, Some(TrackId(1))),
                Call::SelectTrack(TrackKind::Subtitle, None),
                Call::Load(again)
            ]
        );
    }

    /// One video whose source can draw subtitles into its picture, as a server does that
    /// converts a video whose subtitles are pictures. It notes whether they are in it.
    struct Captioned(Rc<Cell<bool>>);

    impl Source for Captioned {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn locate(&mut self, item: &ItemId, can: &PlayerCapabilities) -> Pending<Located> {
            Items(1).locate(item, can)
        }

        fn drawn(&self, _: &ItemId) -> Vec<Drawn> {
            vec![Drawn {
                name: "Pictures".to_owned(),
                detail: None,
                language: Some("fra".to_owned()),
                on: self.0.get(),
            }]
        }

        fn set_drawn(&mut self, _: &ItemId, _: usize) {
            self.0.set(true);
        }

        fn picked(&mut self, _: &ItemId, kind: TrackKind, _: Option<&player::Track>) {
            if kind == TrackKind::Subtitle {
                self.0.set(false);
            }
        }

        /// The player's subtitles are its number 1, the ones it draws itself its number 7.
        fn numbered(&self, _: &ItemId, kind: TrackKind, number: i32) -> Option<Numbered> {
            match (kind, number) {
                (TrackKind::Subtitle, 1) => Some(Numbered::Track(TrackId(1))),
                (TrackKind::Subtitle, 7) => Some(Numbered::Drawn(0)),
                _ => None,
            }
        }
    }

    #[gpui::test]
    fn subtitles_the_source_draws_into_the_picture_are_listed_after_the_players(
        cx: &mut TestAppContext,
    ) {
        let on = Rc::new(Cell::new(false));
        let source = Box::new(Captioned(on.clone()));
        let (view, handle, cx) = playing_from(source, PlayerOptions::default(), cx);
        let click = |on: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(on).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
        };
        handle.advance_time(Duration::from_secs(60), Instant::now());
        hear(&view, &handle, cx);
        handle.clear_calls();

        // No subtitles in what plays, and a list all the same: none, and the source's.
        click("subtitles", cx);
        assert!(cx.debug_bounds("track-none").is_some());
        click("drawn-0", cx);
        hear(&view, &handle, cx);
        assert!(on.get());
        assert_eq!(cx.debug_bounds("drawn-0"), None, "the list closes");
        // The item is located again and goes on from where it was.
        let mut again = LoadRequest::new(fake_url(&ItemId::from("item-1")), MediaKind::Video);
        again.start = Duration::from_secs(60);
        assert_eq!(handle.calls(), [Call::Load(again.clone())]);

        // The key goes to the next, which is none. Switching the player's own off is not
        // enough: the picture has to come anew, without them.
        let none = Call::SelectTrack(TrackKind::Subtitle, None);
        handle.clear_calls();
        cx.simulate_keystrokes("s");
        hear(&view, &handle, cx);
        assert!(!on.get());
        assert_eq!(handle.calls(), [none.clone(), Call::Load(again.clone())]);

        // With subtitles of the player's as well, the key goes through none, the player's
        // and the source's.
        handle.emit(offers(1, None));
        hear(&view, &handle, cx);
        handle.clear_calls();
        cx.simulate_keystrokes("s");
        hear(&view, &handle, cx);
        let words = Call::SelectTrack(TrackKind::Subtitle, Some(TrackId(1)));
        assert_eq!(handle.calls(), std::slice::from_ref(&words));
        assert!(!on.get());
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        handle.clear_calls();
        cx.simulate_keystrokes("s");
        hear(&view, &handle, cx);
        assert!(on.get());
        assert_eq!(handle.calls(), [Call::Load(again.clone())]);
        // What comes then has no track of the player's on.
        handle.emit(offers(1, None));
        hear(&view, &handle, cx);

        // Asked for from elsewhere by the source's numbers. A track of the player's, or
        // none, while some are in the picture: located again, the source told. The
        // source's own: its to draw.
        let ask = |number, cx: &mut VisualTestContext| {
            handle.clear_calls();
            view.update(cx, |this, cx| {
                this.request(
                    Request::Track(TrackKind::Subtitle, number),
                    CommandSource::RemoteSession,
                    cx,
                );
            });
            hear(&view, &handle, cx);
            (on.get(), handle.calls())
        };
        let anew = Call::Load(again);
        assert_eq!(ask(Some(1), cx), (false, vec![words, anew.clone()]));
        assert_eq!(ask(Some(7), cx), (true, vec![anew.clone()]));
        assert_eq!(ask(None, cx), (false, vec![none.clone(), anew]));
        // None in the picture: the player's own are switched as ever.
        assert_eq!(ask(None, cx), (false, vec![none]));
    }

    fn playing_from(
        source: Box<dyn Source>,
        options: PlayerOptions,
        cx: &mut TestAppContext,
    ) -> (Entity<PlayerView>, FakeHandle, &mut VisualTestContext) {
        let (player, handle) = FakePlayer::with_handle();
        let (view, cx) = cx.add_window_view(|window, cx| {
            keys::bind(cx);
            PlayerView::with_player(Box::new(player), source, options, window, cx)
        });
        hear(&view, &handle, cx);
        handle.clear_calls();
        (view, handle, cx)
    }

    /// Somebody in a group that watches together (docs/decisions/0071): the view plays
    /// nothing until it is told what, starts that where the group is, waits there, and
    /// plays at the moment the group names, by its own clock.
    #[gpui::test]
    fn what_a_group_plays_starts_where_it_is_and_at_its_moment(cx: &mut TestAppContext) {
        let options = PlayerOptions {
            told_what: true,
            ..PlayerOptions::default()
        };
        let (view, handle, cx) = playing_items(2, options, cx);
        assert_eq!(handle.calls(), []);

        let asked = Rc::new(RefCell::new(Vec::new()));
        let (sender, mut asks) = mpsc::unbounded();
        let authority = player::GroupAuthority::new(move |ask| {
            let _ = sender.unbounded_send(ask);
        });
        let items: Vec<QueueItem> = (0..2)
            .map(|n| QueueItem::new(format!("film-{n}").as_str(), MediaKind::Video, "Film"))
            .collect();
        let entry = items[1].queue_id;
        let from = Duration::from_secs(90);
        view.update(cx, |this, cx| {
            this.set_authority(Box::new(authority));
            this.play_as_told(items.clone(), 1, from, false, cx);
        });
        hear(&view, &handle, cx);
        let mut take = |asked: &Rc<RefCell<Vec<player::GroupAsk>>>| {
            while let Ok(ask) = asks.try_recv() {
                asked.borrow_mut().push(ask);
            }
            std::mem::take(&mut *asked.borrow_mut())
        };
        // Paused, then loaded from where the group is; and the group hears it is there.
        let mut request = LoadRequest::new(fake_url(&items[1].item_id), MediaKind::Video);
        request.start = from;
        assert_eq!(handle.calls(), [Call::SetPaused(true), Call::Load(request)]);
        let said = take(&asked);
        assert!(
            matches!(&said[..], [player::GroupAsk::Ready(place)]
                if place.entry == entry && place.position == from && !place.playing),
            "{said:?}"
        );
        handle.clear_calls();

        // Told again of the same, as the server does at times: nothing anew.
        view.update(cx, |this, cx| {
            this.play_as_told(items.clone(), 1, from, false, cx)
        });
        hear(&view, &handle, cx);
        assert_eq!(handle.calls(), []);

        // The group plays in a moment: not before, and then without anybody pressing.
        let moment = Duration::from_millis(60);
        let play = PlaybackCommand::Group {
            act: player::GroupAct::Play,
            entry: Some(entry),
            position: from,
            at: Instant::now() + moment,
        };
        view.update(cx, |this, cx| {
            this.request(Request::Command(play), CommandSource::SyncPlay, cx);
        });
        hear(&view, &handle, cx);
        assert_eq!(handle.calls(), []);
        std::thread::sleep(moment);
        cx.executor().advance_clock(moment);
        hear(&view, &handle, cx);
        assert_eq!(handle.calls(), [Call::SetPaused(false)]);
        handle.clear_calls();

        // What the keys ask goes to the group, and a speed is turned down with a word.
        cx.simulate_keystrokes("space ]");
        hear(&view, &handle, cx);
        assert_eq!(take(&asked), [player::GroupAsk::Pause]);
        assert_eq!(handle.calls(), []);
        let said = view.read_with(cx, |this, _| this.said.clone());
        assert!(said.is_some_and(|said| said.contains("one speed")));

        // The group's queue with one more after what plays: it plays on, and that is to
        // come.
        let mut longer = items.clone();
        longer.push(QueueItem::new("film-9", MediaKind::Video, "Film"));
        view.update(cx, |this, cx| {
            this.play_as_told(longer.clone(), 1, from, false, cx);
        });
        hear(&view, &handle, cx);
        assert_eq!(handle.calls(), []);
        let queued = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                let session = this.session.as_ref().unwrap();
                (session.queue().items().len(), session.state().current)
            })
        };
        assert_eq!(queued(cx), (3, Some(entry)));
        // A group that repeats says the same one anew: it starts over and waits, as for
        // anything the group begins.
        take(&asked);
        view.update(cx, |this, cx| {
            this.play_as_told(longer.clone(), 1, Duration::ZERO, true, cx);
        });
        hear(&view, &handle, cx);
        let calls = handle.calls();
        let again = LoadRequest::new(fake_url(&items[1].item_id), MediaKind::Video);
        assert_eq!(calls, [Call::SetPaused(true), Call::Load(again)]);
        let said = take(&asked);
        assert!(
            matches!(&said[..], [player::GroupAsk::Ready(place)]
                if place.entry == entry && place.position.is_zero()),
            "{said:?}"
        );
        assert_eq!(queued(cx), (3, Some(entry)));
    }

    /// Passes on what the fake player said, which the player's own thread does otherwise.
    fn hear(view: &Entity<PlayerView>, handle: &FakeHandle, cx: &mut VisualTestContext) {
        cx.run_until_parked();
        let events = handle.take_events();
        view.update(cx, |this, cx| {
            for event in events {
                this.on_player_event(event, cx);
            }
        });
        cx.run_until_parked();
    }

    /// A point on the seek bar, `along` of the way from its left end.
    fn on_the_seek_bar(along: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
        let bar = cx.debug_bounds("seek-track").unwrap();
        point(bar.origin.x + bar.size.width * along, bar.center().y)
    }

    fn seeks(handle: &FakeHandle) -> Vec<Duration> {
        handle
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Seek(target) => Some(target),
                _ => None,
            })
            .collect()
    }

    fn close_to(time: Duration, seconds: u64) -> bool {
        time.abs_diff(Duration::from_secs(seconds)) < Duration::from_secs(1)
    }

    #[gpui::test]
    fn keys_reach_the_player(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);

        cx.simulate_keystrokes("space");
        assert_eq!(handle.calls(), [Call::SetPaused(true)]);
        handle.clear_calls();

        // Three steps forward before the player has answered any of them, then one back.
        cx.simulate_keystrokes("right right right left");
        let seconds = |seconds| Call::Seek(Duration::from_secs(seconds));
        assert_eq!(
            handle.calls(),
            [seconds(10), seconds(20), seconds(30), seconds(20)]
        );
        hear(&view, &handle, cx);
        handle.clear_calls();

        cx.simulate_keystrokes("down down up m m");
        assert_eq!(
            handle.calls(),
            [
                Call::SetVolume(0.95),
                Call::SetVolume(0.9),
                Call::SetVolume(0.95),
                Call::SetMuted(true),
                Call::SetMuted(false)
            ]
        );
    }

    #[gpui::test]
    fn the_keys_go_onto_the_bar_and_along_it_and_press_its_buttons(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        handle.clear_calls();
        let on = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.bar_on());
        let menu = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.menu);

        // On the picture the ways to move are for what plays.
        assert_eq!(on(cx), None);
        // Onto the bar: on the button to pause, which what accepts presses.
        cx.simulate_keystrokes("tab");
        assert_eq!(on(cx), Some(BarButton::Pause));
        cx.simulate_keystrokes("enter");
        assert_eq!(handle.calls(), [Call::SetPaused(true)]);
        handle.clear_calls();
        // Along it and no further than its ends, and nothing is sought meanwhile.
        cx.simulate_keystrokes("left left left left");
        assert_eq!(on(cx), Some(BarButton::Rewind));
        for _ in 0..12 {
            cx.simulate_keystrokes("right");
        }
        assert_eq!(on(cx), Some(BarButton::Fullscreen));
        assert_eq!(handle.calls(), []);
        // A button with a list opens it, and the list has the keys until it is closed;
        // then they are on its button again.
        cx.simulate_keystrokes("left left left enter");
        assert_eq!(on(cx), Some(BarButton::Subtitles));
        assert_eq!(menu(cx), Some(Menu::Tracks(TrackKind::Subtitle)));
        cx.simulate_keystrokes("down escape");
        assert_eq!(menu(cx), None);
        assert_eq!(on(cx), Some(BarButton::Subtitles));
        // Down stays on the bar; up and what goes back leave it for the picture, and going
        // back from there leaves the player as before.
        cx.simulate_keystrokes("down");
        assert_eq!(on(cx), Some(BarButton::Subtitles));
        cx.simulate_keystrokes("up");
        assert_eq!(on(cx), None);
        cx.simulate_keystrokes("tab escape");
        assert_eq!(on(cx), None);
        cx.simulate_keystrokes("right");
        assert_eq!(handle.calls(), [Call::Seek(Duration::from_secs(10))]);
    }

    #[gpui::test]
    fn a_narrow_window_has_the_lists_of_tracks_among_the_options(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        handle.emit(offers(2, Some(1)));
        hear(&view, &handle, cx);
        let rows = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                let rows = this.menu_entries(Menu::Quality);
                rows.into_iter().map(|row| row.selector).collect::<Vec<_>>()
            })
        };
        assert!(!rows(cx).iter().any(|row| row.starts_with("to-")));
        // With no room for their buttons, the options lead to them.
        view.update(cx, |this, _| this.wide = false);
        assert_eq!(rows(cx)[..2], ["to-subtitles", "to-audio"]);
        assert!(!view.read_with(cx, |this, _| this.bar_buttons().contains(&BarButton::Audio)));
    }

    #[gpui::test]
    fn a_press_from_outside_the_window_reaches_the_keys_of_its_root_view(cx: &mut TestAppContext) {
        let (_view, handle, cx) = playing(cx);
        let window = cx.update(|window, _| window.window_handle());
        let front = RefCell::new(pad::InFront::default());
        let press = pad::Press {
            button: pad::Button::Accept,
            kind: pad::Kind::Xbox,
        };
        // As the task that hears the reading thread does it: from no window's update. The
        // player is the window's root view here and the key's handler is its own, so it must
        // not be held meanwhile.
        let app: &mut TestAppContext = cx;
        assert!(app.update(|cx| pad::deliver(press, window, &front, cx)));
        assert_eq!(handle.calls(), [Call::SetPaused(true)]);
    }

    #[gpui::test]
    fn a_controller_does_what_the_keys_do(cx: &mut TestAppContext) {
        let options = PlayerOptions {
            can_go_back: true,
            ..PlayerOptions::default()
        };
        let (view, handle, cx) = playing_items(3, options, cx);
        let title = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.title.clone());
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::PlayStation,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        use pad::Button as B;

        // Nothing says what a controller's buttons do until one is used.
        assert!(cx.debug_bounds("pad-legend").is_none());
        press(B::Accept, cx);
        assert!(cx.debug_bounds("pad-legend").is_some());
        press(B::Start, cx);
        assert_eq!(
            handle.calls(),
            [Call::SetPaused(true), Call::SetPaused(false)]
        );
        handle.clear_calls();
        // The ways to move, and the triggers: through what plays, and the volume.
        for button in [
            B::Right,
            B::RightTrigger,
            B::Left,
            B::LeftTrigger,
            B::Down,
            B::Up,
        ] {
            press(button, cx);
        }
        let seconds = |seconds| Call::Seek(Duration::from_secs(seconds));
        assert_eq!(
            handle.calls(),
            [
                seconds(10),
                seconds(20),
                seconds(10),
                seconds(0),
                Call::SetVolume(0.95),
                Call::SetVolume(1.)
            ]
        );
        hear(&view, &handle, cx);
        handle.clear_calls();
        press(B::LeftStick, cx);
        assert_eq!(handle.calls(), [Call::SetMuted(true)]);
        // The bumpers go along the queue.
        press(B::RightBumper, cx);
        hear(&view, &handle, cx);
        assert_eq!(title(cx), "Item 2");
        press(B::LeftBumper, cx);
        hear(&view, &handle, cx);
        assert_eq!(title(cx), "Item 1");
        // And the window knows whose buttons they were, to name them by.
        cx.update(|_, cx| assert_eq!(cx.try_global(), Some(&pad::InUse(pad::Kind::PlayStation))));

        let backs = backs(&view, cx);
        press(B::Back, cx);
        assert_eq!(backs.get(), 1);
    }

    #[gpui::test]
    fn what_is_asked_from_outside_reaches_the_player_too(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let mut ask = |request: Request| {
            view.update(cx, |this, cx| {
                this.request(request, CommandSource::RemoteSession, cx);
            });
        };

        ask(Request::Command(PlaybackCommand::Pause));
        ask(Request::Command(PlaybackCommand::Seek(
            Duration::from_secs(90),
        )));
        ask(Request::VolumeDown);
        ask(Request::VolumeDown);
        ask(Request::VolumeUp);
        ask(Request::ToggleMute);
        ask(Request::ToggleMute);
        assert_eq!(
            handle.calls(),
            [
                Call::SetPaused(true),
                Call::Seek(Duration::from_secs(90)),
                Call::SetVolume(0.95),
                Call::SetVolume(0.9),
                Call::SetVolume(0.95),
                Call::SetMuted(true),
                Call::SetMuted(false)
            ]
        );
    }

    /// A file with two audio tracks and one set of subtitles, as the player would report it,
    /// with these selected (`None` for no subtitles).
    fn offers(audio: i64, subtitles: Option<i64>) -> PlayerEvent {
        let track = |id, kind, title: &str, selected| player::Track {
            id: TrackId(id),
            kind,
            title: Some(title.to_owned()),
            language: None,
            codec: None,
            notes: Default::default(),
            selected,
        };
        PlayerEvent::TracksChanged(vec![
            track(1, TrackKind::Video, "Picture", true),
            track(1, TrackKind::Audio, "Tone A", audio == 1),
            track(2, TrackKind::Audio, "Tone B", audio == 2),
            track(1, TrackKind::Subtitle, "Words", subtitles == Some(1)),
        ])
    }

    #[gpui::test]
    fn a_list_longer_than_the_window_keeps_the_keys_row_in_view(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        // Sixty subtitles, the last of them on: more rows than the window is high.
        let track = |id| player::Track {
            id: TrackId(id),
            kind: TrackKind::Subtitle,
            title: Some(format!("Words {id}")),
            language: None,
            codec: None,
            notes: Default::default(),
            selected: id == 60,
        };
        handle.emit(PlayerEvent::TracksChanged((1..=60).map(track).collect()));
        hear(&view, &handle, cx);
        let seen = |row: &'static str, cx: &mut VisualTestContext| {
            let window = cx.update(|window, _| window.viewport_size());
            let list = cx.debug_bounds("menu").unwrap();
            assert!(list.top() >= px(0.) && list.bottom() <= window.height);
            let row = cx.debug_bounds(row).unwrap();
            row.top() >= list.top() && row.bottom() <= list.bottom()
        };

        // It opens on what is on, which is its last row.
        cx.simulate_keystrokes("shift-s");
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |this, _| this.menu_row), 60);
        assert!(seen("track-60", cx));
        assert!(!seen("track-none", cx));
        // The list stands over the controls, which it takes nothing from.
        let (list, pause) = (cx.debug_bounds("menu"), cx.debug_bounds("pause"));
        assert!(list.unwrap().bottom() <= pause.unwrap().top());
        // And follows the keys to its first.
        for _ in 0..60 {
            cx.simulate_keystrokes("up");
        }
        cx.run_until_parked();
        assert!(seen("track-none", cx));
        assert!(!seen("track-60", cx));
    }

    #[gpui::test]
    fn the_selection_in_a_list_is_where_the_pointer_is(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        let row = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.menu_row);
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        // The options open on their first row.
        press(pad::Button::Select, cx);
        assert_eq!(row(cx), 0);
        // The pointer comes over their last, the one about the keys: that one is lit, and
        // no other.
        let last = view.read_with(cx, |this, _| this.menu_entries(Menu::Quality).len() - 1);
        assert!(last >= 2);
        let keys = cx.debug_bounds("keys").unwrap().center();
        cx.simulate_mouse_move(keys, None, Modifiers::none());
        assert_eq!(row(cx), last);
        // The ways to move go on from there, and the pointer lying where it was does not
        // take the selection back.
        press(pad::Button::Up, cx);
        press(pad::Button::Up, cx);
        cx.run_until_parked();
        assert_eq!(row(cx), last - 2);
        // Until it moves again.
        cx.simulate_mouse_move(keys + gpui::point(px(1.), px(0.)), None, Modifiers::none());
        assert_eq!(row(cx), last);
    }

    #[gpui::test]
    fn a_list_is_gone_through_with_a_controller_and_with_the_keys(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        let list =
            |cx: &mut VisualTestContext| view.read_with(cx, |this, _| (this.menu, this.menu_row));
        use pad::Button as B;

        // Nothing to choose from yet: no list opens.
        press(B::West, cx);
        assert_eq!(list(cx).0, None);
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        handle.clear_calls();

        // The subtitles' list opens on what is on: the row after the one for none.
        press(B::West, cx);
        assert_eq!(list(cx), (Some(Menu::Tracks(TrackKind::Subtitle)), 1));
        assert!(cx.debug_bounds("track-none").is_some());
        // The ways to move go through the list and no further than its ends, and nothing
        // plays differently for it.
        for _ in 0..10 {
            press(B::Down, cx);
        }
        // The one track is the last row, the second: the list has the tracks and nothing
        // else, however they look.
        assert_eq!(list(cx).1, 1);
        assert_eq!(cx.debug_bounds("subtitle-look"), None);
        for _ in 0..11 {
            press(B::Up, cx);
        }
        press(B::Right, cx);
        assert_eq!(list(cx).1, 0);
        assert_eq!(handle.calls(), []);
        // Accept picks the row and closes the list.
        press(B::Accept, cx);
        assert_eq!(
            handle.calls(),
            [Call::SelectTrack(TrackKind::Subtitle, None)]
        );
        assert_eq!(list(cx).0, None);
        handle.clear_calls();

        // Another list's button changes lists, its own closes it, and so does back.
        press(B::West, cx);
        press(B::North, cx);
        assert_eq!(list(cx), (Some(Menu::Tracks(TrackKind::Audio)), 0));
        press(B::North, cx);
        assert_eq!(list(cx).0, None);
        press(B::North, cx);
        press(B::Back, cx);
        assert_eq!(list(cx).0, None);
        assert_eq!(handle.calls(), []);

        // By the keys: shift and the letter, down, enter.
        cx.simulate_keystrokes("shift-a down enter");
        assert_eq!(
            handle.calls(),
            [Call::SelectTrack(TrackKind::Audio, Some(TrackId(2)))]
        );
        assert_eq!(list(cx).0, None);
        // This source has no qualities to choose from: how fast it plays is what the list
        // of options has first, a row where left and right pick, and which leads to the
        // list of all the speeds, on the one it plays at.
        cx.simulate_keystrokes("shift-q");
        assert_eq!(list(cx), (Some(Menu::Quality), 0));
        let rate = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| this.session.as_ref().unwrap().state().rate)
        };
        cx.simulate_keystrokes("right");
        assert_eq!(rate(cx), 1.25);
        press(B::Left, cx);
        press(B::Left, cx);
        assert_eq!(rate(cx), 0.75);
        press(B::Accept, cx);
        assert_eq!(list(cx), (Some(Menu::Speeds), 1));
        press(B::Down, cx);
        press(B::Accept, cx);
        assert_eq!(rate(cx), 1.);
        // The list stays for more of it, and what was picked was said on the picture.
        assert_eq!(list(cx), (Some(Menu::Speeds), 2));
        assert!(cx.debug_bounds("said").is_some());
        // Back is the options, on the row that led here, and back again closes them.
        press(B::Back, cx);
        assert_eq!(list(cx), (Some(Menu::Quality), 0));
        cx.simulate_keystrokes("escape");
        assert_eq!(list(cx).0, None);
        // And by the keys with no list open, no further than the fastest.
        cx.simulate_keystrokes("] ] ] ] ] ] ]");
        assert_eq!(rate(cx), 2.);
        cx.simulate_keystrokes("[");
        assert_eq!(rate(cx), 1.75);
        assert!(view.read_with(cx, |this, _| this.status().ends_with("1.75×")));
    }

    #[gpui::test]
    fn keys_go_to_the_next_audio_track_and_through_the_subtitles(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);

        // Nothing to choose from yet: no buttons, and the keys do nothing.
        assert_eq!(cx.debug_bounds("audio"), None);
        assert_eq!(cx.debug_bounds("subtitles"), None);
        cx.simulate_keystrokes("a s");
        assert_eq!(handle.calls(), []);

        handle.emit(offers(1, None));
        hear(&view, &handle, cx);
        assert!(cx.debug_bounds("audio").is_some() && cx.debug_bounds("subtitles").is_some());
        cx.simulate_keystrokes("a s");
        let audio = |id| Call::SelectTrack(TrackKind::Audio, Some(TrackId(id)));
        let subtitles = |id: Option<i64>| Call::SelectTrack(TrackKind::Subtitle, id.map(TrackId));
        assert_eq!(handle.calls(), [audio(2), subtitles(Some(1))]);
        handle.clear_calls();

        // The player says it did; the next presses go on from there.
        handle.emit(offers(2, Some(1)));
        hear(&view, &handle, cx);
        cx.simulate_keystrokes("a s");
        assert_eq!(handle.calls(), [audio(1), subtitles(None)]);
    }

    /// One video, from a source that notes which tracks somebody picked, by their titles.
    struct Noting(Rc<RefCell<Vec<Pick>>>);

    /// What was playing, the kind of track, and the title of the one picked.
    type Pick = (ItemId, TrackKind, Option<String>);

    impl Source for Noting {
        fn open(&mut self) -> Pending<Opened> {
            Items(1).open()
        }

        fn locate(&mut self, item: &ItemId, can: &PlayerCapabilities) -> Pending<Located> {
            Items(1).locate(item, can)
        }

        fn picked(&mut self, item: &ItemId, kind: TrackKind, track: Option<&player::Track>) {
            let title = track.and_then(|track| track.title.clone());
            self.0.borrow_mut().push((item.clone(), kind, title));
        }
    }

    #[gpui::test]
    fn the_source_is_told_which_track_somebody_picked(cx: &mut TestAppContext) {
        let picked = Rc::new(RefCell::new(Vec::new()));
        let source = Box::new(Noting(picked.clone()));
        let (view, handle, cx) = playing_from(source, PlayerOptions::default(), cx);
        // What the player starts with is nobody's pick.
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        assert_eq!(*picked.borrow(), []);

        // The next audio track, and from the subtitles that are on to none.
        cx.simulate_keystrokes("a s");
        let item = ItemId::from("item-1");
        assert_eq!(
            *picked.borrow(),
            [
                (item.clone(), TrackKind::Audio, Some("Tone B".to_owned())),
                (item.clone(), TrackKind::Subtitle, None)
            ]
        );
        // Asked for from elsewhere counts the same; a track that is not there does not.
        let ask = |track, cx: &mut VisualTestContext| {
            let command = PlaybackCommand::SelectTrack(TrackKind::Subtitle, Some(TrackId(track)));
            view.update(cx, |this, cx| {
                this.request(Request::Command(command), CommandSource::RemoteSession, cx);
            });
        };
        ask(1, cx);
        ask(7, cx);
        assert_eq!(picked.borrow().len(), 3);
        assert_eq!(
            picked.borrow()[2],
            (item, TrackKind::Subtitle, Some("Words".to_owned()))
        );
    }

    #[gpui::test]
    fn how_subtitles_look_is_picked_from_the_options_and_the_player_is_told(
        cx: &mut TestAppContext,
    ) {
        use player::{SubtitleBack, SubtitleColour, SubtitleEdge, SubtitleLook};
        let (view, handle, cx) = playing(cx);
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        assert_eq!(handle.subtitle_look(), SubtitleLook::default());

        // Among the options, after how fast it plays, the way to how they look: a list
        // of its own, with how big they are first, then the colour, how much of the
        // letters there is and how heavy they are, what is around them and in which
        // colour, what is behind them, how high they stand. Enter goes on to the next,
        // and the list stays.
        cx.simulate_keystrokes("shift-q down");
        assert!(cx.debug_bounds("subtitle-look").is_some());
        cx.simulate_keystrokes("enter");
        assert_eq!(view.read_with(cx, |this, _| this.menu), Some(Menu::Look));
        assert_eq!(cx.debug_bounds("speed"), None);
        cx.simulate_keystrokes("down down down down down down");
        assert!(cx.debug_bounds("subtitle-background").is_some());
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(handle.subtitle_look().back, SubtitleBack::Dim);
        assert!(view.read_with(cx, |this, _| this.menu.is_some()));

        // Right and left pick too, and go round.
        cx.simulate_keystrokes("up up right");
        cx.run_until_parked();
        assert_eq!(handle.subtitle_look().edge, SubtitleEdge::Shadow);
        // The edge's colour is the row after it.
        cx.simulate_keystrokes("down left");
        cx.run_until_parked();
        assert!(cx.debug_bounds("subtitle-edge colour").is_some());
        cx.simulate_keystrokes("up up up up left");
        cx.run_until_parked();
        // And the rows that came later: the weight, and the last one, how high.
        cx.simulate_keystrokes("down down enter down down down down enter");
        cx.run_until_parked();
        assert!(cx.debug_bounds("subtitle-position").is_some());
        let look = SubtitleLook {
            colour: SubtitleColour::Green,
            edge: SubtitleEdge::Shadow,
            back: SubtitleBack::Dim,
            weight: player::SubtitleWeight::Bold,
            position: player::SubtitlePosition::Raised,
            edge_colour: player::SubtitleEdgeColour::Blue,
            ..SubtitleLook::default()
        };
        assert_eq!(handle.subtitle_look(), look);
        assert_eq!(cx.update(|_, cx| crate::subtitles::picked(cx)), look);

        // Back is the options, on the row that led here; back again closes them. The key
        // that goes through the subtitles goes over none of these rows.
        cx.simulate_keystrokes("escape");
        let list = view.read_with(cx, |this, _| (this.menu, this.menu_row));
        assert_eq!(list, (Some(Menu::Quality), 1));
        cx.simulate_keystrokes("escape s s s");
        cx.run_until_parked();
        assert_eq!(handle.subtitle_look(), look);
    }

    #[gpui::test]
    fn subtitles_are_as_big_as_everything_else_until_they_are_sized(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        handle.emit(offers(1, Some(1)));
        hear(&view, &handle, cx);
        let step = |cx: &mut VisualTestContext| cx.update(|_, cx| crate::size::picked(cx));
        assert_eq!(handle.subtitle_scale(), 1.);

        // The screen's step is theirs, and the player is told.
        cx.update(|_, cx| crate::size::pick_screen(2, cx));
        cx.run_until_parked();
        assert_eq!(handle.subtitle_scale(), 1.3);

        // How they look, from the options, has their size first. Right and left pick,
        // the list stays, and from then on the screen's step is not theirs.
        cx.simulate_keystrokes("shift-q down enter");
        assert!(cx.debug_bounds("subtitle-size").is_some());
        assert_eq!(cx.debug_bounds("subtitle-size-follows"), None);
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        assert_eq!((step(cx).subtitles(), step(cx).subtitles_own()), (3, true));
        assert_eq!(handle.subtitle_scale(), 1.5);
        assert!(view.read_with(cx, |this, _| this.menu.is_some() && this.on_steps()));
        cx.simulate_keystrokes("left left");
        assert_eq!(step(cx).subtitles(), 1);
        cx.update(|_, cx| crate::size::pick_screen(5, cx));
        cx.run_until_parked();
        assert_eq!(handle.subtitle_scale(), 1.15);

        // Enter goes on to the next step, and a click on a step picks that one.
        cx.simulate_keystrokes("enter");
        assert_eq!(step(cx).subtitles(), 2);
        let last = cx.debug_bounds("subtitle-steps").unwrap();
        cx.simulate_click(
            point(last.right() - px(4.), last.center().y),
            Modifiers::none(),
        );
        assert_eq!(step(cx).subtitles(), crate::size::STEPS - 1);
        assert!(view.read_with(cx, |this, _| this.menu.is_some()));

        // The row under it takes them back to the size of everything else, and goes.
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        assert!(!step(cx).subtitles_own());
        assert_eq!(cx.debug_bounds("subtitle-size-follows"), None);
        assert!(view.read_with(cx, |this, _| this.on_steps()));
        assert_eq!(handle.subtitle_scale(), 2.);
        // None of it is anything played differently.
        assert_eq!(handle.calls(), []);
    }

    #[gpui::test]
    fn a_track_is_picked_from_its_list(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        handle.emit(offers(1, None));
        hear(&view, &handle, cx);
        let click = |on: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(on).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
        };

        // A source with one quality to its name has none to choose: the list of options
        // has how fast it plays, and that is all.
        click("quality", cx);
        assert!(cx.debug_bounds("speed").is_some());
        assert_eq!(cx.debug_bounds("quality-0"), None);
        click("quality", cx);
        assert_eq!(cx.debug_bounds("speed"), None);

        // The list opens on its button and closes on it again, on escape, and on a click
        // beside it, none of which touches playback.
        click("subtitles", cx);
        assert!(cx.debug_bounds("track-none").is_some() && cx.debug_bounds("track-1").is_some());
        click("subtitles", cx);
        assert_eq!(cx.debug_bounds("track-none"), None);
        click("subtitles", cx);
        cx.simulate_keystrokes("escape");
        assert_eq!(cx.debug_bounds("track-none"), None);
        click("subtitles", cx);
        cx.simulate_click(point(px(200.), px(200.)), Modifiers::none());
        assert_eq!(cx.debug_bounds("track-none"), None);
        assert_eq!(handle.calls(), []);

        // A row picks its track and closes the list.
        click("subtitles", cx);
        click("track-1", cx);
        assert_eq!(
            handle.calls(),
            [Call::SelectTrack(TrackKind::Subtitle, Some(TrackId(1)))]
        );
        assert_eq!(cx.debug_bounds("track-1"), None);
        handle.clear_calls();

        // The audio list has no row for none.
        click("audio", cx);
        assert_eq!(cx.debug_bounds("track-none"), None);
        click("track-2", cx);
        assert_eq!(
            handle.calls(),
            [Call::SelectTrack(TrackKind::Audio, Some(TrackId(2)))]
        );
    }

    #[gpui::test]
    fn what_is_added_from_outside_plays_when_its_turn_comes(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing_items(1, PlayerOptions::default(), cx);
        let ask = |command, cx: &mut VisualTestContext| {
            view.update(cx, |this, cx| {
                this.request(Request::Command(command), CommandSource::RemoteSession, cx);
            });
        };
        let added = |name: &str| QueueItem::new(name, MediaKind::Video, name);
        // One to the end, then two right after what plays, the second of them first: as a
        // list is added to play next.
        for (name, next) in [("last", false), ("second", true), ("first", true)] {
            let item = added(name);
            ask(PlaybackCommand::Enqueue { item, next }, cx);
        }
        hear(&view, &handle, cx);
        handle.clear_calls();
        for _ in 0..3 {
            ask(PlaybackCommand::Next, cx);
            hear(&view, &handle, cx);
        }
        let loaded = |name: &str| {
            Call::Load(LoadRequest::new(
                fake_url(&ItemId::from(name)),
                MediaKind::Video,
            ))
        };
        // What follows is also handed to the player ahead of its turn; that is not looked at.
        let mut calls = handle.calls();
        calls.retain(|call| matches!(call, Call::Load(_)));
        assert_eq!(calls, [loaded("first"), loaded("second"), loaded("last")]);
    }

    #[gpui::test]
    fn what_follows_is_offered_near_the_end_to_take_or_to_leave(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing_items(3, PlayerOptions::default(), cx);
        let finished = Rc::new(Cell::new(0));
        let counted = finished.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, _: &Finished, _| {
                counted.set(counted.get() + 1)
            })
            .detach();
        });
        let play = |time: Duration, cx: &mut VisualTestContext| {
            handle.advance_time(time, Instant::now());
            hear(&view, &handle, cx);
        };
        let offered = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.next_up());
        let queued = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| this.session.as_ref().unwrap().queue().len())
        };

        // Not while there is plenty left; then with the seconds that are.
        play(FAKE_DURATION - Duration::from_secs(30), cx);
        assert_eq!((offered(cx), cx.debug_bounds("next-up")), (None, None));
        play(Duration::from_millis(24_500), cx);
        assert_eq!(offered(cx), Some(("Item 2".to_owned(), 6)));
        assert!(cx.debug_bounds("next-up").is_some());

        // Taken: the next one plays at once, and nothing is offered at its beginning.
        let now = cx.debug_bounds("next-now").unwrap().center();
        cx.simulate_click(now, Modifiers::none());
        hear(&view, &handle, cx);
        let title = view.read_with(cx, |this, _| this.title.clone());
        assert_eq!((title.as_str(), offered(cx)), ("Item 2", None));

        // Left: what follows goes from the queue and from the player, and this one is the
        // last. What came before stays.
        play(FAKE_DURATION - Duration::from_secs(4), cx);
        assert_eq!(offered(cx), Some(("Item 3".to_owned(), 4)));
        handle.clear_calls();
        cx.simulate_keystrokes("escape");
        hear(&view, &handle, cx);
        assert_eq!(handle.calls(), [Call::ClearAppended]);
        assert_eq!((offered(cx), queued(cx), finished.get()), (None, 2, 0));
        handle.finish_current();
        hear(&view, &handle, cx);
        assert_eq!(finished.get(), 1);
    }

    /// Two videos of a source that keeps what was chosen: nothing goes on by itself, and a
    /// step is half a minute.
    struct Chosen;

    impl Source for Chosen {
        fn open(&mut self) -> Pending<Opened> {
            Items(2).open()
        }

        fn locate(&mut self, item: &ItemId, can: &PlayerCapabilities) -> Pending<Located> {
            Items(2).locate(item, can)
        }

        fn goes_on(&self) -> bool {
            false
        }

        fn step(&self) -> Option<Duration> {
            Some(Duration::from_secs(30))
        }
    }

    #[gpui::test]
    fn what_follows_waits_to_be_asked_for_where_nothing_goes_on_by_itself(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing_from(Box::new(Chosen), PlayerOptions::default(), cx);
        let title = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.title.clone());

        // A step is as long as the source says was chosen.
        handle.clear_calls();
        cx.simulate_keystrokes("right");
        assert_eq!(handle.calls(), [Call::Seek(Duration::from_secs(30))]);

        // At its end the first one stays, and the second is offered with nothing counted.
        handle.advance_time(FAKE_DURATION, Instant::now());
        hear(&view, &handle, cx);
        handle.finish_current();
        hear(&view, &handle, cx);
        let offered = view.read_with(cx, |this, _| this.next_up());
        assert_eq!(offered, Some(("Item 2".to_owned(), 0)));
        assert_eq!(title(cx), "Item 1");

        // Asked for, it plays.
        let now = cx.debug_bounds("next-now").unwrap().center();
        cx.simulate_click(now, Modifiers::none());
        hear(&view, &handle, cx);
        assert_eq!(title(cx), "Item 2");
    }

    #[gpui::test]
    fn one_thing_plays_after_another_and_then_it_is_over(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing_items(2, PlayerOptions::default(), cx);
        let finished = std::rc::Rc::new(Cell::new(0));
        let counted = finished.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, _: &Finished, _| {
                counted.set(counted.get() + 1)
            })
            .detach();
        });
        let title = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.title.clone());
        let url = |n: u32| fake_url(&ItemId::from(format!("item-{n}").as_str()));
        assert_eq!(title(cx), "Item 1");
        assert_eq!(handle.loaded(), Some(url(1)));
        assert!(cx.debug_bounds("next").is_some() && cx.debug_bounds("previous").is_some());

        // The first one ends: the second plays, without anyone asking.
        handle.finish_current();
        hear(&view, &handle, cx);
        assert_eq!(
            (title(cx), handle.loaded()),
            ("Item 2".to_owned(), Some(url(2)))
        );
        assert_eq!(finished.get(), 0);

        // Back to the first by key, on to the second by button.
        cx.simulate_keystrokes("p");
        hear(&view, &handle, cx);
        assert_eq!(
            (title(cx), handle.loaded()),
            ("Item 1".to_owned(), Some(url(1)))
        );
        let next = cx.debug_bounds("next").unwrap().center();
        cx.simulate_click(next, Modifiers::none());
        hear(&view, &handle, cx);
        assert_eq!(
            (title(cx), handle.loaded()),
            ("Item 2".to_owned(), Some(url(2)))
        );

        // The last one ends: it is over, said once.
        handle.finish_current();
        hear(&view, &handle, cx);
        assert_eq!(finished.get(), 1);
        hear(&view, &handle, cx);
        assert_eq!(finished.get(), 1);
    }

    #[gpui::test]
    fn one_thing_alone_has_no_next_or_previous(cx: &mut TestAppContext) {
        let (_view, handle, cx) = playing(cx);
        assert_eq!(cx.debug_bounds("next"), None);
        assert_eq!(cx.debug_bounds("previous"), None);
        cx.simulate_keystrokes("n");
        assert_eq!(handle.loaded(), Some(fake_url(&ItemId::from("item-1"))));
    }

    #[gpui::test]
    fn the_system_is_told_what_plays_and_what_it_asks_is_done(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let told = view.read_with(cx, |this, _| this.told()).unwrap();
        assert_eq!(told.title, view.read_with(cx, |this, _| this.title.clone()));
        assert_eq!(
            (told.duration, told.position, told.paused),
            (Some(FAKE_DURATION), Duration::ZERO, false)
        );

        let mut press = |pressed: Pressed| view.update(cx, |this, cx| this.pressed(pressed, cx));
        press(Pressed::Toggle);
        press(Pressed::Play);
        press(Pressed::Pause);
        press(Pressed::To(Duration::from_secs(30)));
        let (forward, by) = (true, Some(Duration::from_secs(15)));
        press(Pressed::Step { forward, by });
        let (forward, by) = (false, None);
        press(Pressed::Step { forward, by });
        // What comes from outside is no further than the end, whatever it says.
        press(Pressed::To(Duration::MAX));
        let (forward, by) = (true, Some(Duration::MAX));
        press(Pressed::Step { forward, by });
        assert_eq!(
            handle.calls(),
            [
                Call::SetPaused(true),
                Call::SetPaused(false),
                Call::SetPaused(true),
                Call::Seek(Duration::from_secs(30)),
                Call::Seek(Duration::from_secs(45)),
                Call::Seek(Duration::from_secs(45) - STEP),
                Call::Seek(FAKE_DURATION),
                Call::Seek(FAKE_DURATION),
            ]
        );
        let told = view.read_with(cx, |this, _| this.told()).unwrap();
        assert_eq!((told.position, told.paused), (FAKE_DURATION, true));
    }

    #[gpui::test]
    fn what_played_to_its_end_plays_again(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let loads = |handle: &FakeHandle| {
            let calls = handle.calls().into_iter();
            calls.filter(|call| matches!(call, Call::Load(_))).count()
        };

        handle.finish_current();
        hear(&view, &handle, cx);
        handle.clear_calls();
        assert!(view.read_with(cx, |this, _| this.over()));
        // Nothing to step through or to wait for, and the button says what it would do.
        assert_eq!(cx.debug_bounds("rewind"), None);
        assert_eq!(cx.debug_bounds("turning"), None);

        // By the key that plays, from the start.
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert!(cx.debug_bounds("turning").is_some(), "it loads");
        hear(&view, &handle, cx);
        assert_eq!(loads(&handle), 1);
        assert!(view.read_with(cx, |this, _| !this.over() && this.loaded().is_some()));

        // And by the button.
        handle.finish_current();
        hear(&view, &handle, cx);
        handle.clear_calls();
        let play = cx.debug_bounds("pause").unwrap().center();
        cx.simulate_click(play, Modifiers::none());
        hear(&view, &handle, cx);
        assert_eq!(loads(&handle), 1);
    }

    #[gpui::test]
    fn what_went_wrong_is_tried_again_and_not_said_over_the_next(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing_items(2, PlayerOptions::default(), cx);
        let wrong = |cx: &mut VisualTestContext| {
            view.update(cx, |this, cx| {
                this.problem = Some("the file went away".to_owned());
                cx.notify();
            });
            cx.run_until_parked();
        };
        let said = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.problem.clone());
        let loads = |handle: &FakeHandle| {
            let calls = handle.calls().into_iter();
            calls.filter(|call| matches!(call, Call::Load(_))).count()
        };

        // While it plays all the same, pause is pause, and the problem stays said.
        wrong(cx);
        cx.simulate_keystrokes("space space");
        assert_eq!(
            handle.calls(),
            [Call::SetPaused(true), Call::SetPaused(false)]
        );
        assert!(said(cx).is_some());
        // Its button tries again: what plays is asked for anew.
        handle.clear_calls();
        let retry = cx.debug_bounds("retry").unwrap().center();
        cx.simulate_click(retry, Modifiers::none());
        hear(&view, &handle, cx);
        assert_eq!(said(cx), None);
        assert_eq!(loads(&handle), 1);
        assert!(!handle.calls().contains(&Call::SetPaused(true)));

        // Where nothing plays any more, the key that plays tries again.
        view.update(cx, |this, cx| this.press(PlaybackCommand::Stop, cx));
        hear(&view, &handle, cx);
        wrong(cx);
        handle.clear_calls();
        cx.simulate_keystrokes("space");
        hear(&view, &handle, cx);
        assert_eq!(said(cx), None);
        assert_eq!(loads(&handle), 1);

        // And it is not said over the next thing.
        wrong(cx);
        cx.simulate_keystrokes("n");
        assert_eq!(said(cx), None);
    }

    #[gpui::test]
    fn the_bar_steps_as_the_arrows_do_and_what_a_key_did_is_said(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let click = |on: &'static str, cx: &mut VisualTestContext| {
            let at = cx.debug_bounds(on).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
        };

        click("forward", cx);
        click("forward", cx);
        click("rewind", cx);
        assert_eq!(seeks(&handle), [STEP, STEP * 2, STEP]);
        // A step shows on the bar, and is not said.
        assert_eq!(cx.debug_bounds("said"), None);

        // How loud is said, for a window with no room for the line too, and goes away.
        cx.simulate_keystrokes("down");
        let said = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.said.clone());
        assert_eq!(said(cx).as_deref(), Some("Volume 95%"));
        assert!(cx.debug_bounds("said").is_some());
        cx.simulate_keystrokes("m");
        assert_eq!(said(cx).as_deref(), Some("Sound off"));
        cx.executor()
            .advance_clock(SAID_FOR + Duration::from_millis(100));
        cx.run_until_parked();
        assert_eq!(said(cx), None);
        // Not what a drag does: the line shows that under the pointer.
        let half = on_the_volume(0.5, cx);
        cx.simulate_click(half, Modifiers::none());
        assert_eq!(said(cx), None);
    }

    #[gpui::test]
    fn steps_stop_at_both_ends(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);

        cx.simulate_keystrokes("left");
        assert_eq!(seeks(&handle), [Duration::ZERO]);
        handle.clear_calls();

        view.update(cx, |this, cx| {
            this.press(
                PlaybackCommand::Seek(FAKE_DURATION - Duration::from_secs(4)),
                cx,
            );
        });
        handle.clear_calls();
        cx.simulate_keystrokes("right");
        assert_eq!(seeks(&handle), [FAKE_DURATION]);

        // Asked from outside, a step is the same step.
        handle.clear_calls();
        view.update(cx, |this, cx| {
            this.request(Request::StepBack, CommandSource::RemoteSession, cx);
        });
        assert_eq!(seeks(&handle), [FAKE_DURATION - STEP]);
        handle.clear_calls();
        view.update(cx, |this, cx| {
            this.request(Request::StepForward, CommandSource::RemoteSession, cx);
        });
        assert_eq!(seeks(&handle), [FAKE_DURATION]);
    }

    #[gpui::test]
    fn a_click_on_the_seek_bar_goes_there_and_does_not_pause(cx: &mut TestAppContext) {
        let (_view, handle, cx) = playing(cx);

        let quarter = on_the_seek_bar(0.25, cx);
        cx.simulate_mouse_down(quarter, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(quarter, MouseButton::Left, Modifiers::none());

        let calls = handle.calls();
        assert!(
            matches!(calls[..], [Call::Seek(target)] if close_to(target, 45)),
            "{calls:?}"
        );
    }

    #[gpui::test]
    fn a_drag_seeks_once_where_it_is_let_go(cx: &mut TestAppContext) {
        let (_view, handle, cx) = playing(cx);

        let start = on_the_seek_bar(0.1, cx);
        let middle = on_the_seek_bar(0.5, cx);
        // Let go below the bar and past its right end: still a seek, to the end.
        let end = on_the_seek_bar(1., cx) + point(px(40.), px(-200.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
        assert_eq!(handle.calls(), []);
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());

        assert_eq!(handle.calls(), [Call::Seek(FAKE_DURATION)]);
    }

    /// A point on the volume's line, `along` of the way from its left end.
    fn on_the_volume(along: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
        let bar = cx.debug_bounds("volume").unwrap();
        point(bar.origin.x + bar.size.width * along, bar.center().y)
    }

    /// The volume in hundredths and whether the sound is off, as the session has them.
    fn sound_of(view: &Entity<PlayerView>, cx: &mut VisualTestContext) -> (i32, bool) {
        view.read_with(cx, |this, _| {
            let state = this.session.as_ref().unwrap().state();
            ((state.volume * 100.).round() as i32, state.muted)
        })
    }

    #[gpui::test]
    fn the_volume_follows_a_drag_along_its_line_at_once(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let half = on_the_volume(0.5, cx);
        // Above the line and before its left end: silence, and still the drag.
        let out = on_the_volume(0., cx) + point(px(-40.), px(-200.));

        cx.simulate_mouse_down(half, MouseButton::Left, Modifiers::none());
        assert_eq!(sound_of(&view, cx), (50, false));
        cx.simulate_mouse_move(out, MouseButton::Left, Modifiers::none());
        assert_eq!(sound_of(&view, cx), (0, false));
        cx.simulate_mouse_up(out, MouseButton::Left, Modifiers::none());
        // Nothing of it reached the picture behind, which a click pauses.
        assert!(!handle.calls().contains(&Call::SetPaused(true)));

        // Let go, the pointer moves nothing any more.
        handle.clear_calls();
        cx.simulate_mouse_move(half, None, Modifiers::none());
        assert_eq!(handle.calls(), []);
        // From silence the button goes back to where the drag began, not to the last
        // little that the drag went through.
        cx.simulate_keystrokes("m");
        assert_eq!(sound_of(&view, cx), (100, false));
    }

    #[gpui::test]
    fn turning_it_up_is_sound_on_again(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);

        cx.simulate_keystrokes("down down m");
        assert_eq!(sound_of(&view, cx), (90, true));
        handle.clear_calls();
        cx.simulate_keystrokes("up");
        assert_eq!(
            handle.calls(),
            [Call::SetVolume(0.95), Call::SetMuted(false)]
        );
        // Turning it down leaves the sound off.
        cx.simulate_keystrokes("m down");
        assert_eq!(sound_of(&view, cx), (90, true));
    }

    #[gpui::test]
    fn a_wheel_turns_the_volume_a_step_for_each_notch(cx: &mut TestAppContext) {
        let (view, _handle, cx) = playing(cx);
        let turn = |delta, on, cx: &mut VisualTestContext| {
            cx.simulate_event(gpui::ScrollEvent {
                position: on,
                delta,
                ..Default::default()
            });
        };
        let picture = point(px(200.), px(200.));
        let lines = |lines| ScrollDelta::Lines(point(0., lines));

        turn(lines(-2.), picture, cx);
        assert_eq!(sound_of(&view, cx), (90, false));
        // Over the bar as over the picture.
        let bar = cx.debug_bounds("mute").unwrap().center();
        turn(lines(1.), bar, cx);
        assert_eq!(sound_of(&view, cx), (95, false));
        // A trackpad says how far in pixels, and less than a step waits for the rest.
        let pixels = |pixels: f32| ScrollDelta::Pixels(point(px(0.), px(pixels)));
        turn(pixels(-WHEEL_STEP / 2.), picture, cx);
        assert_eq!(sound_of(&view, cx), (95, false));
        turn(pixels(-WHEEL_STEP / 2.), picture, cx);
        assert_eq!(sound_of(&view, cx), (90, false));
        // With a list open the wheel is the list's.
        view.update(cx, |this, _| this.menu = Some(Menu::Quality));
        turn(lines(-1.), picture, cx);
        assert_eq!(sound_of(&view, cx), (90, false));
    }

    #[gpui::test]
    fn what_plays_next_is_as_loud_as_what_played_last(cx: &mut TestAppContext) {
        let quiet = Sound {
            volume: 0.4,
            muted: true,
        };
        cx.update(|cx| sound::pick(quiet, cx));
        let (view, _handle, cx) = playing(cx);
        assert_eq!(sound_of(&view, cx), (40, true));

        // And what is turned here is what is picked for the next.
        cx.simulate_keystrokes("up");
        let picked = cx.update(|_, cx| sound::picked(cx));
        assert_eq!((picked.volume, picked.muted), (0.45, false));
    }

    #[gpui::test]
    fn a_scripted_run_plays_at_full_volume_and_picks_nothing(cx: &mut TestAppContext) {
        let quiet = Sound {
            volume: 0.4,
            muted: true,
        };
        cx.update(|cx| sound::pick(quiet, cx));
        let scripted = PlayerOptions {
            scripted: true,
            ..PlayerOptions::default()
        };
        let (view, _handle, cx) = playing_with(scripted, cx);
        assert_eq!(sound_of(&view, cx), (100, false));
        cx.simulate_keystrokes("down");
        assert_eq!(cx.update(|_, cx| sound::picked(cx)), quiet);
    }

    #[gpui::test]
    fn putting_the_pointer_away_is_no_key_to_anybody(cx: &mut TestAppContext) {
        let (_view, handle, cx) = playing(cx);
        cx.executor()
            .advance_clock(HIDE_AFTER + Duration::from_millis(100));
        cx.run_until_parked();
        assert_eq!(handle.covered_bottom(), 0.);

        cx.update(pad::pointer_away);
        cx.run_until_parked();
        // The controls stay away and nothing was done.
        assert_eq!(handle.covered_bottom(), 0.);
        assert_eq!(handle.calls(), []);
    }

    #[gpui::test]
    fn a_click_on_the_picture_pauses_and_one_on_a_button_does_only_its_own(
        cx: &mut TestAppContext,
    ) {
        let (view, handle, cx) = playing(cx);

        cx.simulate_click(point(px(200.), px(200.)), Modifiers::none());
        assert_eq!(handle.calls(), [Call::SetPaused(true)]);
        hear(&view, &handle, cx);
        handle.clear_calls();

        let mute = cx.debug_bounds("mute").unwrap().center();
        cx.simulate_click(mute, Modifiers::none());
        assert_eq!(handle.calls(), [Call::SetMuted(true)]);
        handle.clear_calls();

        // The keys still work after a click on a button.
        cx.simulate_keystrokes("space");
        assert_eq!(handle.calls(), [Call::SetPaused(false)]);
    }

    #[gpui::test]
    fn the_line_of_keys_says_play_while_nothing_moves(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let first = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.said().1[0]);
        assert_eq!(first(cx), ("space", "pause"));
        cx.simulate_keystrokes("space");
        hear(&view, &handle, cx);
        assert_eq!(first(cx), ("space", "play"));
        // The way out is said early, where a narrow window still has it.
        let keys = view.read_with(cx, |this, _| this.said().1);
        assert!(keys.iter().position(|pair| *pair == ("esc", "back")) < Some(3));
    }

    /// How often the view asked to be left.
    fn backs(view: &Entity<PlayerView>, cx: &mut VisualTestContext) -> std::rc::Rc<Cell<u32>> {
        let count = std::rc::Rc::new(Cell::new(0));
        let counted = count.clone();
        cx.update(|_, cx| {
            cx.subscribe(view, move |_, _: &Back, _| counted.set(counted.get() + 1))
                .detach();
        });
        count
    }

    #[gpui::test]
    fn escape_and_the_back_button_ask_to_leave_and_leave_playback_alone(cx: &mut TestAppContext) {
        let options = PlayerOptions {
            can_go_back: true,
            ..PlayerOptions::default()
        };
        let (view, handle, cx) = playing_with(options, cx);
        let backs = backs(&view, cx);

        cx.simulate_keystrokes("escape");
        assert_eq!(backs.get(), 1);
        let button = cx.debug_bounds("back").unwrap().center();
        cx.simulate_click(button, Modifiers::none());
        assert_eq!(backs.get(), 2);
        // And a pointer's own button for going back, wherever the pointer is.
        let back = MouseButton::Navigate(NavigationDirection::Back);
        cx.simulate_mouse_down(point(px(200.), px(200.)), back, Modifiers::none());
        cx.simulate_mouse_up(point(px(200.), px(200.)), back, Modifiers::none());
        assert_eq!(backs.get(), 3);
        assert_eq!(handle.calls(), []);
    }

    #[gpui::test]
    fn a_player_with_nowhere_to_go_back_to_offers_no_way_back(cx: &mut TestAppContext) {
        let (view, _handle, cx) = playing(cx);
        let backs = backs(&view, cx);

        cx.simulate_keystrokes("escape");
        assert_eq!(backs.get(), 0);
        assert_eq!(cx.debug_bounds("back"), None);
    }

    #[gpui::test]
    fn a_group_watched_with_is_said_and_left_from_its_list(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        handle.clear_calls();
        let left = Rc::new(Cell::new(0));
        let counted = left.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, wish: &GroupWish, _| {
                if *wish == GroupWish::Leave {
                    counted.set(counted.get() + 1);
                }
            })
            .detach();
        });
        let list =
            |cx: &mut VisualTestContext| view.read_with(cx, |this, _| (this.menu, this.menu_row));

        // Nobody watches along: no sign, and its key opens nothing.
        assert_eq!(cx.debug_bounds("together"), None);
        cx.simulate_keystrokes("shift-g");
        assert_eq!(list(cx).0, None);

        let company = Company {
            name: "ada's group".to_owned(),
            with: "With bo".to_owned(),
            members: 2,
            order: None,
        };
        view.update(cx, |this, cx| this.set_company(Some(company), cx));
        cx.run_until_parked();
        // The sign opens the list, which says which group it is, on the row that changes
        // nothing.
        let sign = cx.debug_bounds("together").unwrap().center();
        cx.simulate_click(sign, Modifiers::none());
        assert_eq!(list(cx), (Some(Menu::Company), 0));
        assert!(cx.debug_bounds("company-named").is_some());
        cx.simulate_keystrokes("enter");
        assert_eq!((list(cx).0, left.get()), (None, 0));
        // Its key opens it too, and the row after leaves: said to whoever holds the view.
        cx.simulate_keystrokes("shift-g down enter");
        assert_eq!((list(cx).0, left.get()), (None, 1));

        // A controller has no button left for it, and gets there through the options.
        let press = |button, cx: &mut VisualTestContext| {
            let press = pad::Press {
                button,
                kind: pad::Kind::Xbox,
            };
            cx.update(|window, cx| pad::press(press, window, cx));
        };
        use pad::Button as B;
        press(B::Select, cx);
        let row = view.read_with(cx, |this, _| {
            let rows = this.menu_entries(Menu::Quality);
            rows.iter()
                .position(|row| row.pick == MenuPick::Open(Menu::Company))
        });
        for _ in 0..row.unwrap() {
            press(B::Down, cx);
        }
        press(B::Accept, cx);
        assert_eq!(list(cx), (Some(Menu::Company), 0));
        press(B::Down, cx);
        press(B::Accept, cx);
        assert_eq!((list(cx).0, left.get()), (None, 2));

        // While the group plays something, the order it plays in and how it goes on are
        // rows between the two: each asks whoever holds the view, and the list stays, to
        // say what came of it.
        let wished = Rc::new(RefCell::new(Vec::new()));
        let heard = wished.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, wish: &GroupWish, _| {
                heard.borrow_mut().push(*wish);
            })
            .detach();
        });
        let playing = |shuffled, repeat| Company {
            name: "ada's group".to_owned(),
            with: "With bo".to_owned(),
            members: 2,
            order: Some((shuffled, repeat)),
        };
        view.update(cx, |this, cx| {
            this.set_company(Some(playing(false, RepeatMode::Off)), cx);
        });
        cx.simulate_keystrokes("shift-g down enter down enter");
        assert_eq!(list(cx), (Some(Menu::Company), 2));
        assert_eq!(
            std::mem::take(&mut *wished.borrow_mut()),
            [GroupWish::Shuffle(true), GroupWish::Repeat(RepeatMode::All)]
        );
        // The group has it: the rows say so, and the next pick goes on from there.
        view.update(cx, |this, cx| {
            this.set_company(Some(playing(true, RepeatMode::All)), cx);
        });
        let rows = view.read_with(cx, |this, _| this.menu_entries(Menu::Company));
        assert_eq!(
            (rows[1].on, rows[2].stands.as_deref(), rows.len()),
            (true, Some("All"), 4)
        );
        cx.simulate_keystrokes("enter");
        assert_eq!(
            std::mem::take(&mut *wished.borrow_mut()),
            [GroupWish::Repeat(RepeatMode::One)]
        );
        // Opened again it is on the row that changes nothing, though a switch is on.
        cx.simulate_keystrokes("escape shift-g");
        assert_eq!(list(cx), (Some(Menu::Company), 0));
        cx.simulate_keystrokes("down down");
        // A click on the switch does as the keys do. Leaving is the last row still.
        let switch = cx.debug_bounds("group-shuffle").unwrap().center();
        cx.simulate_click(switch, Modifiers::none());
        assert_eq!(
            std::mem::take(&mut *wished.borrow_mut()),
            [GroupWish::Shuffle(false)]
        );
        // The selection is on the row that was clicked: where the pointer is.
        assert_eq!(list(cx), (Some(Menu::Company), 1));
        cx.simulate_keystrokes("down down enter");
        assert_eq!((list(cx).0, left.get()), (None, 3));
        // The group plays nothing any more: the rows go, and the list is not left on one
        // that is no longer there.
        cx.simulate_keystrokes("shift-g down down down");
        view.update(cx, |this, cx| {
            this.set_company(
                Some(Company {
                    order: None,
                    ..playing(false, RepeatMode::Off)
                }),
                cx,
            );
        });
        assert_eq!(list(cx), (Some(Menu::Company), 1));
        cx.simulate_keystrokes("escape");

        // The group gone, so are the sign and the list about it.
        cx.simulate_keystrokes("shift-g");
        assert_eq!(list(cx).0, Some(Menu::Company));
        view.update(cx, |this, cx| this.set_company(None, cx));
        cx.run_until_parked();
        assert_eq!(list(cx).0, None);
        assert_eq!(cx.debug_bounds("together"), None);
        // And none of it did anything to what plays.
        assert_eq!(handle.calls(), []);
    }

    #[gpui::test]
    fn subtitles_are_kept_clear_of_the_controls_while_they_show(cx: &mut TestAppContext) {
        let (_view, handle, cx) = playing(cx);
        let height = cx.update(|window, _| f32::from(window.viewport_size().height));
        assert_eq!(handle.covered_bottom(), CONTROLS_HEIGHT / height);

        cx.executor()
            .advance_clock(HIDE_AFTER + Duration::from_millis(100));
        cx.run_until_parked();
        assert_eq!(handle.covered_bottom(), 0.);

        cx.simulate_mouse_move(point(px(200.), px(200.)), None, Modifiers::none());
        assert_eq!(handle.covered_bottom(), CONTROLS_HEIGHT / height);
    }

    #[gpui::test]
    fn pointing_at_the_seek_bar_says_the_time_there(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        hear(&view, &handle, cx);
        let pointed = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, cx| this.seek_bar.read(cx).pointed_at())
        };
        assert_eq!((pointed(cx), cx.debug_bounds("seek-time")), (None, None));

        let at = on_the_seek_bar(0.25, cx);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        let quarter = FAKE_DURATION / 4;
        assert!(pointed(cx).is_some_and(|time| time.abs_diff(quarter) < Duration::from_secs(1)));
        // Said above the bar, around the pointer.
        let (label, bar) = (
            cx.debug_bounds("seek-time").unwrap(),
            cx.debug_bounds("seek-track").unwrap(),
        );
        assert!(label.bottom() <= bar.top(), "{label:?} {bar:?}");
        assert!(label.left() < at.x && at.x < label.right());
        // Nothing was asked of the player by pointing.
        assert_eq!(seeks(&handle), []);

        cx.simulate_mouse_move(point(px(200.), px(200.)), None, Modifiers::none());
        assert_eq!((pointed(cx), cx.debug_bounds("seek-time")), (None, None));
    }

    #[gpui::test]
    fn the_moment_under_the_pointer_is_shown_from_its_sheet(cx: &mut TestAppContext) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let source = Pictured {
            asked: asked.clone(),
        };
        let (view, handle, cx) = playing_from(Box::new(source), PlayerOptions::default(), cx);
        hear(&view, &handle, cx);
        let point_at = |along: f32, cx: &mut VisualTestContext| {
            let at = on_the_seek_bar(along, cx);
            cx.simulate_mouse_move(at, None, Modifiers::none());
            cx.run_until_parked();
            at
        };
        let picture = |cx: &mut VisualTestContext| cx.debug_bounds("seek-picture");
        assert_eq!((picture(cx), asked.borrow().len()), (None, 0));

        // 45 s in: the fifth picture, which is on the first sheet.
        let pointer = point_at(0.25, cx);
        assert_eq!(*asked.borrow(), [0]);
        let (shown, time, bar) = (
            picture(cx).unwrap(),
            cx.debug_bounds("seek-time").unwrap(),
            cx.debug_bounds("seek-track").unwrap(),
        );
        // Above the time, around the pointer.
        assert!(shown.bottom() <= time.top(), "{shown:?} {time:?}");
        assert!((shown.center().x - pointer.x).abs() < px(1.), "{shown:?}");
        // Another moment on the same sheet asks for nothing.
        point_at(0.3, cx);
        assert_eq!(*asked.borrow(), [0]);
        // Near the ends the picture stays between them. The last picture is on the third sheet.
        point_at(0., cx);
        assert!(picture(cx).unwrap().left() >= bar.left());
        point_at(0.99, cx);
        assert_eq!(*asked.borrow(), [0, 2]);
        assert!(picture(cx).unwrap().right() <= bar.right());

        // A sheet that cannot be had: the time by itself, and no asking over and over.
        point_at(0.5, cx);
        point_at(0.55, cx);
        assert_eq!(*asked.borrow(), [0, 2, 1]);
        assert_eq!(picture(cx), None);
        assert!(cx.debug_bounds("seek-time").is_some());

        // What a scripted run prints of it.
        let pointing = |cx: &mut VisualTestContext| {
            view.read_with(cx, |this, cx| this.seek_bar.read(cx).pointing())
        };
        assert_eq!(pointing(cx).as_deref(), Some("1:39"));
        point_at(0.25, cx);
        assert_eq!(pointing(cx).as_deref(), Some("0:45 with its picture"));

        // Nothing was asked of the player, and off the bar nothing shows.
        assert_eq!(seeks(&handle), []);
        cx.simulate_mouse_move(point(px(200.), px(200.)), None, Modifiers::none());
        assert_eq!((picture(cx), pointing(cx)), (None, None));
    }

    #[gpui::test]
    fn the_controls_go_away_while_playing_and_come_back(cx: &mut TestAppContext) {
        let (view, handle, cx) = playing(cx);
        let shown = |cx: &mut VisualTestContext| cx.debug_bounds("seek-track").is_some();
        let wait = |cx: &mut VisualTestContext| {
            cx.executor()
                .advance_clock(HIDE_AFTER + Duration::from_millis(100));
            cx.run_until_parked();
        };
        assert!(shown(cx));

        wait(cx);
        assert!(!shown(cx));

        cx.simulate_mouse_move(point(px(200.), px(200.)), None, Modifiers::none());
        assert!(shown(cx));

        // Movement keeps them: two thirds of the wait, twice, with a move in between.
        for _ in 0..2 {
            cx.executor().advance_clock(HIDE_AFTER * 2 / 3);
            cx.run_until_parked();
            assert!(shown(cx));
            cx.simulate_mouse_move(point(px(210.), px(200.)), None, Modifiers::none());
        }

        // A key brings them back too, and while paused they stay.
        wait(cx);
        assert!(!shown(cx));
        cx.simulate_keystrokes("space");
        hear(&view, &handle, cx);
        assert!(shown(cx));
        wait(cx);
        assert!(shown(cx));
    }

    fn take(args: &[&str]) -> (Result<Option<Check>, String>, Vec<String>) {
        let mut args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        (Check::take(&mut args), args)
    }

    #[test]
    fn frames_that_came_late_are_counted_against_the_usual_time_between_two() {
        let start = Instant::now();
        let times = [0, 8, 16, 24, 48, 56].map(|ms| start + Duration::from_millis(ms));
        assert_eq!(
            paced(&times).as_deref(),
            Some("drawn=5 usual=8.00ms longest=24.00ms late=1")
        );
        assert_eq!(paced(&times[..1]), None);
    }

    #[test]
    fn the_check_options_are_taken_out_and_the_rest_is_left() {
        let (check, rest) = take(&[
            "a.mkv",
            "--check",
            "2.5",
            "--other",
            "--shot",
            "out.png",
            "--keys",
            "space wait:1.5 f type:a/B point:300,-26.5 click:10,-20 pad:accept pad:lb hold:a.mkv drop:b/c.mkv close quit",
            "--frames",
        ]);
        assert_eq!(
            check,
            Ok(Some(Check {
                after: Duration::from_millis(2500),
                shot: Some("out.png".into()),
                steps: vec![
                    Step::Key(Keystroke::parse("space").unwrap()),
                    Step::Wait(Duration::from_millis(1500)),
                    Step::Key(Keystroke::parse("f").unwrap()),
                    Step::Type("a/B".to_owned()),
                    Step::Point(300., -26.5),
                    Step::Click(10., -20.),
                    Step::Pad(pad::Button::Accept),
                    Step::Pad(pad::Button::LeftBumper),
                    Step::Hold("a.mkv".into()),
                    Step::Drop("b/c.mkv".into()),
                    Step::Close,
                    Step::Quit
                ],
                frames: true,
            }))
        );
        assert_eq!(rest, ["a.mkv", "--other"]);

        let (check, rest) = take(&["a.mkv"]);
        assert_eq!(check, Ok(None));
        assert_eq!(rest, ["a.mkv"]);
    }

    #[test]
    fn nonsense_is_refused() {
        for args in [
            &["--check"][..],
            &["--check", "soon"],
            &["--check", "0"],
            &["--check", "2", "--shot"],
            &["--shot", "x.png"],
            &["--keys", "space"],
            &["--check", "2", "--keys", "no-such-modifier-x"],
            &["--check", "2", "--keys", "wait:soon"],
            &["--check", "2", "--keys", "wait:-1"],
            &["--check", "2", "--keys", "point:300"],
            &["--check", "2", "--keys", "point:300,low"],
            &["--check", "2", "--keys", "pad:turbo"],
        ] {
            assert!(take(args).0.is_err(), "{args:?}");
        }
    }
}
