//! Keeping the program's window above the others, where the platform has a way to ask.

use gpui::Window;

/// Whether there is a way here. A Wayland compositor decides it by itself and takes no
/// asking, and for X11 none is built. Not in a test either: its window is none of the
/// system's.
pub(crate) const ALLOWED: bool = cfg!(all(target_os = "macos", not(test)));

/// `NSFloatingWindowLevel`: above the windows of every program, below menus.
#[cfg(all(target_os = "macos", not(test)))]
const FLOATING: isize = 3;

/// Puts `window` above the others, or back among them.
#[cfg(all(target_os = "macos", not(test)))]
pub(crate) fn keep(window: &Window, above: bool) -> Result<(), String> {
    let ns_window = crate::shot::ns_window(window)?;
    let level = if above { FLOATING } else { 0 };
    // SAFETY: a live `NSWindow`; `setLevel:` takes an integer and returns nothing.
    let _: () = unsafe { objc2::msg_send![ns_window, setLevel: level] };
    Ok(())
}

/// Whether `window` is above the others, as the window itself says.
#[cfg(all(target_os = "macos", not(test)))]
pub(crate) fn kept(window: &Window) -> bool {
    let Ok(ns_window) = crate::shot::ns_window(window) else {
        return false;
    };
    // SAFETY: a live `NSWindow`; `level` returns an integer.
    let level: isize = unsafe { objc2::msg_send![ns_window, level] };
    level >= FLOATING
}

/// Where there is no way, and in a test, which only looks at what the window does about it.
#[cfg(any(test, not(target_os = "macos")))]
pub(crate) fn keep(_: &Window, _: bool) -> Result<(), String> {
    if cfg!(test) {
        Ok(())
    } else {
        Err("this platform has no way to ask for it".to_owned())
    }
}

#[cfg(any(test, not(target_os = "macos")))]
pub(crate) fn kept(_: &Window) -> bool {
    false
}
