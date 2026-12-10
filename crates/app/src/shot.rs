//! A picture of the program's own window, for scripted runs.

use gpui::Window;
use std::{path::Path, process::Command};

/// The program that takes the picture, with everything but the file to write.
#[cfg(target_os = "macos")]
fn camera(window: &Window) -> Result<Command, String> {
    use objc2::{msg_send, runtime::AnyObject};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // Fully qualified: `gpui::Window` has a `window_handle` of its own that is something else.
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("not an AppKit window".to_owned());
    };
    // SAFETY: GPUI hands out its window's live `NSView`; `window` returns its `NSWindow` or
    // nil, and `windowNumber` an integer.
    let number: isize = unsafe {
        let view: *mut AnyObject = handle.ns_view.as_ptr().cast();
        let ns_window: *mut AnyObject = msg_send![view, window];
        if ns_window.is_null() {
            return Err("the view is in no window".to_owned());
        }
        msg_send![ns_window, windowNumber]
    };
    let mut camera = Command::new("screencapture");
    camera.args(["-x", "-o", "-l", &number.to_string()]);
    Ok(camera)
}

#[cfg(target_os = "linux")]
fn camera(_: &Window) -> Result<Command, String> {
    Ok(Command::new("grim"))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn camera(_: &Window) -> Result<Command, String> {
    Err("not built for this platform yet".to_owned())
}

/// Saves a picture of `window` as a PNG. On macOS it is of this window only, also when another
/// one covers part of it. Covered whole, GPUI stops drawing, and the picture is of what it
/// drew last. On Linux it is everything the compositor shows: a Wayland client cannot know
/// where its window is.
pub fn screenshot(window: &Window, to: &Path) -> Result<(), String> {
    let mut camera = camera(window)?;
    let name = camera.get_program().to_string_lossy().into_owned();
    let status = camera
        .arg(to)
        .status()
        .map_err(|error| format!("{name}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name}: {status}"))
    }
}
