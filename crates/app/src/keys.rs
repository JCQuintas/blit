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
        NextAudio,
        NextSubtitles,
        NextQuality,
        NextItem,
        PreviousItem,
        Back
    ]
);

/// What a controller's buttons do in the player, for the line that says so
/// (`pad::legend`).
pub(crate) const PAD_LEGEND: [(crate::pad::Button, &str); 9] = {
    use crate::pad::Button as B;
    [
        (B::Accept, "pause"),
        (B::West, "subtitles"),
        (B::North, "audio"),
        (B::Select, "quality"),
        (B::LeftBumper, "previous"),
        (B::RightBumper, "next"),
        (B::LeftStick, "sound"),
        (B::RightStick, "full screen"),
        (B::Back, "back"),
    ]
};

/// The key context of the player window's root.
pub(crate) const CONTEXT: &str = "Player";

pub(crate) fn bind(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("space", TogglePause, context),
        KeyBinding::new("left", StepBack, context),
        KeyBinding::new("right", StepForward, context),
        KeyBinding::new("up", VolumeUp, context),
        KeyBinding::new("down", VolumeDown, context),
        KeyBinding::new("m", ToggleMute, context),
        KeyBinding::new("f", ToggleFullscreen, context),
        KeyBinding::new("a", NextAudio, context),
        KeyBinding::new("s", NextSubtitles, context),
        KeyBinding::new("q", NextQuality, context),
        KeyBinding::new("n", NextItem, context),
        KeyBinding::new("p", PreviousItem, context),
        // Closes a menu, leaves full screen, or goes back to where the player was opened from.
        KeyBinding::new("escape", Back, context),
        // A controller's buttons (`crate::pad`). Its ways to move are the arrow keys above:
        // left and right through what plays, up and down for the volume.
        KeyBinding::new("padaccept", TogglePause, context),
        KeyBinding::new("padstart", TogglePause, context),
        KeyBinding::new("padback", Back, context),
        KeyBinding::new("padwest", NextSubtitles, context),
        KeyBinding::new("padnorth", NextAudio, context),
        KeyBinding::new("padselect", NextQuality, context),
        KeyBinding::new("padlb", PreviousItem, context),
        KeyBinding::new("padrb", NextItem, context),
        KeyBinding::new("padlt", StepBack, context),
        KeyBinding::new("padrt", StepForward, context),
        KeyBinding::new("padls", ToggleMute, context),
        KeyBinding::new("padrs", ToggleFullscreen, context),
    ]);
}
