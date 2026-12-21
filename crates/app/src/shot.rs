//! A picture of the program's own window, for scripted runs.

use gpui::Window;
use std::{path::Path, process::Command};

/// The system's own window that `window` is, alive as long as `window` is.
#[cfg(target_os = "macos")]
pub(crate) fn ns_window(window: &Window) -> Result<*mut objc2::runtime::AnyObject, String> {
    use objc2::{msg_send, runtime::AnyObject};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // Fully qualified: `gpui::Window` has a `window_handle` of its own that is something else.
    let handle = HasWindowHandle::window_handle(window).map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("not an AppKit window".to_owned());
    };
    let view: *mut AnyObject = handle.ns_view.as_ptr().cast();
    // SAFETY: GPUI hands out its window's live `NSView`; `window` returns its `NSWindow` or
    // nil.
    let ns_window: *mut AnyObject = unsafe { msg_send![view, window] };
    if ns_window.is_null() {
        return Err("the view is in no window".to_owned());
    }
    Ok(ns_window)
}

/// The window's handle as Windows knows it (`HWND`), as a number.
#[cfg(target_os = "windows")]
pub(crate) fn hwnd(window: &Window) -> Result<isize, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // Fully qualified: `gpui::Window` has a `window_handle` of its own that is something else.
    let raw = HasWindowHandle::window_handle(window)
        .map_err(|error| error.to_string())?
        .as_raw();
    match raw {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        other => Err(format!("not a window of Windows: {other:?}")),
    }
}

/// What the system's list of what plays wants to know the window by: its handle on
/// Windows, and nothing anywhere else.
pub(crate) fn for_the_system(window: &Window) -> Option<isize> {
    #[cfg(target_os = "windows")]
    return hwnd(window).ok();
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        None
    }
}

/// The program that takes the picture, with everything but the file to write.
#[cfg(target_os = "macos")]
fn camera(window: &Window) -> Result<Command, String> {
    let ns_window = ns_window(window)?;
    // SAFETY: a live `NSWindow`; `windowNumber` returns an integer.
    let number: isize = unsafe { objc2::msg_send![ns_window, windowNumber] };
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
