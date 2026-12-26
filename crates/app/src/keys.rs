//! What the keyboard does while something plays.

use gpui::{App, KeyBinding, actions};

actions!(
    player,
    [
        TogglePause,
        StepBack,
        StepForward,
        VolumeUp,
        VolumeDown,
        ToggleMute,
        ToggleFullscreen,
        ToggleMini,
        NextAudio,
        NextSubtitles,
        NextQuality,
        NextItem,
        PreviousItem,
        Back,
        AudioList,
        SubtitlesList,
        QualityList,
        GroupList,
        ListUp,
        ListDown,
        ListPick,
        ListLess,
        ListMore,
        Skip,
        Slower,
        Faster,
        ToBar,
        BarLeft,
        BarRight,
        BarPress,
        BarLeave
    ]
);

/// What a controller's buttons do in the player, for the line that says so
/// (`pad::legend`). Few: only what the buttons do here that they do not do everywhere.
/// That one accepts, here pauses, and one goes back is known of any controller
/// (docs/decisions/0067); the rest of the buttons do what the bar's buttons do.
pub(crate) const PAD_LEGEND: [(crate::pad::Button, &str); 3] = {
    use crate::pad::Button as B;
    [
        (B::West, "subtitles"),
        (B::North, "audio"),
        (B::Select, "options"),
    ]
};

/// And while one of the player's lists is open: nothing, where accept picks and back
/// closes.
pub(crate) const PAD_LIST_LEGEND: [(crate::pad::Button, &str); 0] = [];

/// And while the list is on a row of steps, such as the size of subtitles.
pub(crate) const PAD_STEPS_LEGEND: [(crate::pad::Button, &str); 2] = [
    (crate::pad::Button::Left, "smaller"),
    (crate::pad::Button::Right, "bigger"),
];

/// And while a stretch of what plays can be skipped: accept does that, start still pauses.
pub(crate) const PAD_SKIP_LEGEND: [(crate::pad::Button, &str); 2] = [
    (crate::pad::Button::Accept, "skip"),
    (crate::pad::Button::Start, "pause"),
];

/// What the keys do while something plays, for the line that says so to somebody at them:
/// what is needed most first, the way out among it.
pub(crate) const KEYS_LEGEND: [(&str, &str); 9] = [
    ("space", "pause"),
    ("left right", "seek"),
    ("esc", "back"),
    ("up down", "volume"),
    ("shift-s", "subtitles"),
    ("shift-a", "audio"),
    ("shift-q", "options"),
    ("f", "full screen"),
    ("m", "mute"),
];

/// And while a list is open, and while a stretch can be skipped.
pub(crate) const KEYS_LIST_LEGEND: [(&str, &str); 2] = [("enter", "pick"), ("esc", "close")];
pub(crate) const KEYS_STEPS_LEGEND: [(&str, &str); 3] = [
    ("left right", "smaller, bigger"),
    ("enter", "next size"),
    ("esc", "close"),
];
pub(crate) const KEYS_SKIP_LEGEND: [(&str, &str); 2] = [("enter", "skip"), ("space", "pause")];
/// And on the row that says how fast it plays.
pub(crate) const KEYS_SPEED_LEGEND: [(&str, &str); 3] = [
    ("left right", "slower, faster"),
    ("enter", "all speeds"),
    ("esc", "close"),
];
pub(crate) const PAD_SPEED_LEGEND: [(crate::pad::Button, &str); 2] = [
    (crate::pad::Button::Left, "slower"),
    (crate::pad::Button::Right, "faster"),
];

/// The key context of the player window's root.
pub(crate) const CONTEXT: &str = "Player";
/// And while a list (audio, subtitles, quality) is open over it: the ways to move go through
/// the list then, not through what plays.
pub(crate) const LIST_CONTEXT: &str = "PlayerList";
/// And while a stretch of what plays can be skipped: the player's, and one thing more.
pub(crate) const SKIP_CONTEXT: &str = "Player Skippable";
/// And while the keys are on the bar's buttons (docs/decisions/0081): the player's, with
/// the ways to move going along the bar.
pub(crate) const BAR_CONTEXT: &str = "Player OnBar";

pub(crate) fn bind(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("space", TogglePause, context),
        // As a controller's accept does: enter is what plays everywhere else.
        KeyBinding::new("enter", TogglePause, context),
        KeyBinding::new("left", StepBack, context),
        KeyBinding::new("right", StepForward, context),
        KeyBinding::new("up", VolumeUp, context),
        KeyBinding::new("down", VolumeDown, context),
        KeyBinding::new("m", ToggleMute, context),
        // As in mpv and VLC. A controller gets to it in the list of options.
        KeyBinding::new("[", Slower, context),
        KeyBinding::new("]", Faster, context),
        KeyBinding::new("f", ToggleFullscreen, context),
        // Small and above the other windows, where the platform has a way. A controller
        // gets to it as a row of the options ("Picture in picture"): its buttons are all
        // taken.
        KeyBinding::new("t", ToggleMini, context),
        KeyBinding::new("a", NextAudio, context),
        KeyBinding::new("s", NextSubtitles, context),
        KeyBinding::new("q", NextQuality, context),
        KeyBinding::new("n", NextItem, context),
        KeyBinding::new("p", PreviousItem, context),
        // Closes a menu, leaves full screen, or goes back to where the player was opened from.
        KeyBinding::new("escape", Back, context),
        // Onto the bar's buttons, for whoever has no key for what they do.
        KeyBinding::new("tab", ToBar, context),
        // The keys a remote control or a keyboard has for what plays, as a browser names
        // them, where it hands them to the page and does not keep them for itself.
        KeyBinding::new("mediaplaypause", TogglePause, context),
        KeyBinding::new("mediarewind", StepBack, context),
        KeyBinding::new("mediafastforward", StepForward, context),
        KeyBinding::new("mediatracknext", NextItem, context),
        KeyBinding::new("mediatrackprevious", PreviousItem, context),
        // A controller's buttons (`crate::pad`). Its ways to move are the arrow keys above:
        // left and right through what plays, up and down for the volume.
        KeyBinding::new("padaccept", TogglePause, context),
        KeyBinding::new("padstart", TogglePause, context),
        KeyBinding::new("padback", Back, context),
        // The lists themselves, to see what there is before picking: by the keys with shift,
        // and by a controller, which has buttons enough to do without the blind next.
        KeyBinding::new("shift-a", AudioList, context),
        KeyBinding::new("shift-s", SubtitlesList, context),
        KeyBinding::new("shift-q", QualityList, context),
        // What there is to do about a group watched with. A controller gets to it in the
        // list of options: its buttons are all taken.
        KeyBinding::new("shift-g", GroupList, context),
        KeyBinding::new("padwest", SubtitlesList, context),
        KeyBinding::new("padnorth", AudioList, context),
        KeyBinding::new("padselect", QualityList, context),
        KeyBinding::new("padlb", PreviousItem, context),
        KeyBinding::new("padrb", NextItem, context),
        KeyBinding::new("padlt", StepBack, context),
        KeyBinding::new("padrt", StepForward, context),
        KeyBinding::new("padls", ToggleMute, context),
        KeyBinding::new("padrs", ToggleFullscreen, context),
        KeyBinding::new(crate::legend::KEY, crate::legend::ShowKeys, context),
    ]);
    // After the player's own: these take the button that accepts from pausing while there
    // is something to skip.
    let skippable = Some("Player && Skippable");
    cx.bind_keys([
        KeyBinding::new("enter", Skip, skippable),
        KeyBinding::new("padaccept", Skip, skippable),
    ]);
    // After those two: on the bar the ways to move go along it, and what accepts presses
    // the button they are on.
    let bar = Some("Player && OnBar");
    cx.bind_keys([
        KeyBinding::new("left", BarLeft, bar),
        KeyBinding::new("right", BarRight, bar),
        KeyBinding::new("enter", BarPress, bar),
        KeyBinding::new("padaccept", BarPress, bar),
        KeyBinding::new("up", BarLeave, bar),
        KeyBinding::new("down", ToBar, bar),
        KeyBinding::new("tab", BarLeave, bar),
        KeyBinding::new("escape", BarLeave, bar),
        KeyBinding::new("padback", BarLeave, bar),
    ]);
    let list = Some(LIST_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", ListUp, list),
        KeyBinding::new("down", ListDown, list),
        KeyBinding::new("left", ListLess, list),
        KeyBinding::new("right", ListMore, list),
        KeyBinding::new("enter", ListPick, list),
        KeyBinding::new("padaccept", ListPick, list),
        KeyBinding::new("escape", Back, list),
        KeyBinding::new("padback", Back, list),
        // The key or button of a list closes it when it is the one open, else opens its own.
        KeyBinding::new("shift-a", AudioList, list),
        KeyBinding::new("shift-s", SubtitlesList, list),
        KeyBinding::new("shift-q", QualityList, list),
        KeyBinding::new("shift-g", GroupList, list),
        KeyBinding::new("padwest", SubtitlesList, list),
        KeyBinding::new("padnorth", AudioList, list),
        KeyBinding::new("padselect", QualityList, list),
        KeyBinding::new(crate::legend::KEY, crate::legend::ShowKeys, list),
    ]);
}
