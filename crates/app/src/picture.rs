//! Where the picture goes in a window, which is different on every platform: a view inside the
//! window (macOS), a surface below it (Wayland), a child window over it (X11). The window code
//! sees one type and does not care which.

use gpui::{AnyElement, App, Window};
use player_mpv::MpvPlayer;
use std::path::Path;

/// Whether windows have to be opened transparent for the picture to be seen. On Wayland the
/// picture is below the window; elsewhere the setting changes nothing that matters.
pub(crate) const TRANSPARENT_WINDOW: bool = cfg!(target_os = "linux");

pub(crate) use platform::Picture;

#[cfg(target_os = "macos")]
mod platform {
    use super::{AnyElement, App, MpvPlayer, Path, Window};
    use gpui::{NativeView, div, prelude::*};
    use player::{Player as _, VideoSurface};

    /// The view mpv draws into, and GPUI's handle for it.
    pub(crate) struct Picture {
        view: player_mpv::VideoView,
        native: NativeView,
    }

    impl Picture {
        /// Makes the player's video output for this window.
        pub(crate) fn attach(
            player: &mut MpvPlayer,
            window: &mut Window,
            cx: &mut App,
        ) -> Result<Self, String> {
            let view = player
                .create_video_view()
                .map_err(|error| error.to_string())?;
            // SAFETY: a live `NSView` that is in no view hierarchy yet, as GPUI asks; windows
            // and their views are made on the main thread.
            let native = unsafe { NativeView::new(view.ns_view(), window, cx) }
                .map_err(|error| error.to_string())?;
            native.set_background(gpui::black(), cx);
            player
                .attach_surface(VideoSurface::AppKit)
                .map_err(|error| error.to_string())?;
            Ok(Self { view, native })
        }

        /// What to put under the controls, where the picture is part of the window's content.
        pub(crate) fn element(&self) -> Option<AnyElement> {
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .child(self.native.clone())
                    .into_any_element(),
            )
        }

        /// Whether the window must paint nothing where the picture is.
        pub(crate) fn shows_through_the_window(&self) -> bool {
            false
        }

        /// Keeps the picture in step with the window. Called on every render.
        pub(crate) fn sync(&self, window: &Window) {
            self.view
                .set_backing_scale(f64::from(window.scale_factor()));
        }

        /// Frames drawn so far, where that can be known.
        pub(crate) fn frames_drawn(&self) -> Option<u64> {
            Some(self.view.frames_drawn())
        }

        /// Saves a picture of this window only, also when another one covers it.
        pub(crate) fn screenshot(&self, to: &Path) -> Result<(), String> {
            use objc2::{msg_send, runtime::AnyObject};
            // SAFETY: `ns_view` is a live `NSView`; `window` returns its `NSWindow` or nil, and
            // `windowNumber` an integer.
            let number: isize = unsafe {
                let view: *mut AnyObject = self.view.ns_view().as_ptr().cast();
                let ns_window: *mut AnyObject = msg_send![view, window];
                if ns_window.is_null() {
                    return Err("the view is in no window".to_owned());
                }
                msg_send![ns_window, windowNumber]
            };
            let status = std::process::Command::new("screencapture")
                .args(["-x", "-o", "-l", &number.to_string()])
                .arg(to)
                .status()
                .map_err(|error| format!("screencapture: {error}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("screencapture: {status}"))
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{AnyElement, App, MpvPlayer, Path, Window};
    use player::{Player as _, VideoSurface};
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

    pub(crate) enum Picture {
        /// A surface of the player's below the window's.
        Wayland(player_mpv::WaylandVideo),
        /// A child window of mpv's over the window's content. Nothing the window draws shows
        /// over it (docs/decisions/0006).
        X11,
    }

    /// The window's size in buffer pixels, and its scale.
    // ponytail: whole-number scales only. A fractional scale needs wp_viewporter on the
    // picture's surface; until then the picture is drawn at the next whole scale up.
    fn buffer_size(window: &Window) -> (i32, i32, i32) {
        let scale = window.scale_factor().ceil().max(1.) as i32;
        let size = window.viewport_size();
        let pixels = |length: gpui::Pixels| (f32::from(length) as i32 * scale).max(1);
        (pixels(size.width), pixels(size.height), scale)
    }

    impl Picture {
        /// Makes the player's video output for this window.
        pub(crate) fn attach(
            player: &mut MpvPlayer,
            window: &mut Window,
            _: &mut App,
        ) -> Result<Self, String> {
            // Fully qualified: `gpui::Window` has a `window_handle` of its own that is something else.
            let raw_window = HasWindowHandle::window_handle(window)
                .map_err(|error| error.to_string())?
                .as_raw();
            let raw_display = HasDisplayHandle::display_handle(window)
                .map_err(|error| error.to_string())?
                .as_raw();
            match (raw_window, raw_display) {
                (RawWindowHandle::Wayland(surface), RawDisplayHandle::Wayland(display)) => {
                    // SAFETY: GPUI hands out its window's live `wl_display` and `wl_surface`.
                    // The view that owns this picture and the player is dropped with the window.
                    let video = unsafe {
                        player.create_wayland_video(
                            display.display,
                            surface.surface,
                            buffer_size(window),
                        )
                    }
                    .map_err(|error| error.to_string())?;
                    let surface = VideoSurface::Wayland {
                        display: display.display.as_ptr() as usize,
                        surface: surface.surface.as_ptr() as usize,
                    };
                    player
                        .attach_surface(surface)
                        .map_err(|error| error.to_string())?;
                    Ok(Self::Wayland(video))
                }
                (RawWindowHandle::Xcb(window), _) => {
                    let surface = VideoSurface::Xcb {
                        window: window.window.get(),
                    };
                    player
                        .attach_surface(surface)
                        .map_err(|error| error.to_string())?;
                    Ok(Self::X11)
                }
                (other, _) => Err(format!(
                    "no video output for this kind of window: {other:?}"
                )),
            }
        }

        /// What to put under the controls, where the picture is part of the window's content.
        pub(crate) fn element(&self) -> Option<AnyElement> {
            None
        }

        /// Whether the window must paint nothing where the picture is.
        pub(crate) fn shows_through_the_window(&self) -> bool {
            matches!(self, Self::Wayland(_))
        }

        /// Keeps the picture in step with the window. Called on every render.
        pub(crate) fn sync(&self, window: &Window) {
            if let Self::Wayland(video) = self {
                let (width, height, scale) = buffer_size(window);
                video.set_size(width, height, scale);
            }
        }

        /// Frames drawn so far, where that can be known.
        pub(crate) fn frames_drawn(&self) -> Option<u64> {
            match self {
                Self::Wayland(video) => Some(video.frames_drawn()),
                // mpv presents by itself there.
                Self::X11 => None,
            }
        }

        /// Saves a picture of the screen. A Wayland client cannot know where its window is, so
        /// this is everything the compositor shows.
        pub(crate) fn screenshot(&self, to: &Path) -> Result<(), String> {
            let status = std::process::Command::new("grim")
                .arg(to)
                .status()
                .map_err(|error| format!("grim: {error}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("grim: {status}"))
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod platform {
    use super::{AnyElement, App, MpvPlayer, Path, Window};

    /// No video output is built for this platform yet (docs/decisions/0005).
    pub(crate) struct Picture;

    impl Picture {
        pub(crate) fn attach(
            _: &mut MpvPlayer,
            _: &mut Window,
            _: &mut App,
        ) -> Result<Self, String> {
            Err("no video output on this platform yet: sound only".to_owned())
        }

        pub(crate) fn element(&self) -> Option<AnyElement> {
            None
        }

        pub(crate) fn shows_through_the_window(&self) -> bool {
            false
        }

        pub(crate) fn sync(&self, _: &Window) {}

        pub(crate) fn frames_drawn(&self) -> Option<u64> {
            None
        }

        pub(crate) fn screenshot(&self, _: &Path) -> Result<(), String> {
            Err("not built for this platform yet".to_owned())
        }
    }
}
