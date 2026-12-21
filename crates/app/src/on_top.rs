//! Keeping the program's window above the others, where the platform has a way to ask.

use gpui::Window;

/// Whether there is a way here. A Wayland compositor decides it by itself and takes no
/// asking, and for X11 none is built. Not in a test either: its window is none of the
/// system's.
pub(crate) const ALLOWED: bool = cfg!(all(
    any(target_os = "macos", target_os = "windows"),
    not(test)
));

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

/// The window's handle, as Windows' own calls take it.
#[cfg(all(target_os = "windows", not(test)))]
fn hwnd(window: &Window) -> Result<windows::Win32::Foundation::HWND, String> {
    let handle = crate::shot::hwnd(window)?;
    Ok(windows::Win32::Foundation::HWND(
        handle as *mut std::ffi::c_void,
    ))
}

/// Puts `window` above the others, or back among them: Windows keeps a window that is
/// "topmost" above every one that is not.
#[cfg(all(target_os = "windows", not(test)))]
pub(crate) fn keep(window: &Window, above: bool) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    let hwnd = hwnd(window)?;
    let place = if above { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: a live window's handle. With these flags the call changes the window's place
    // among the others and nothing else: not where it is, how big, or which is active.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(place),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|error| error.to_string())
}

/// Whether `window` is above the others, as the window itself says.
#[cfg(all(target_os = "windows", not(test)))]
pub(crate) fn kept(window: &Window) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_TOPMOST};
    let Ok(hwnd) = hwnd(window) else {
        return false;
    };
    // SAFETY: a live window's handle; the call reads its extended style.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    style as u32 & WS_EX_TOPMOST.0 != 0
}

/// Where there is no way, and in a test, which only looks at what the window does about it.
#[cfg(any(test, not(any(target_os = "macos", target_os = "windows"))))]
pub(crate) fn keep(_: &Window, _: bool) -> Result<(), String> {
    if cfg!(test) {
        Ok(())
    } else {
        Err("this platform has no way to ask for it".to_owned())
    }
}

#[cfg(any(test, not(any(target_os = "macos", target_os = "windows"))))]
pub(crate) fn kept(_: &Window) -> bool {
    false
}
