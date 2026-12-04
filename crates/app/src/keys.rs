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
        Back
    ]
);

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
        // Out of full screen, or back to where the player was opened from.
        KeyBinding::new("escape", Back, context),
    ]);
}
