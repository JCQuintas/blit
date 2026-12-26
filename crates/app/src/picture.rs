//! What plays, and where its picture goes in a window, which is different on every platform:
//! a view inside the window (macOS), a surface below it (Wayland), a child window over it
//! (X11) or under what the window draws (Windows, with GPUI told so), an element of the page
//! under the window's canvas (a browser). The window code sees
//! one type of each and does not care which.

use gpui::{AnyElement, App, Window};
use player::PlayerEvent;

#[cfg(target_arch = "wasm32")]
pub(crate) use player_html::HtmlPlayer as Engine;
/// The player there is here: mpv, or in a browser its own.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use player_mpv::MpvPlayer as Engine;

/// Whether the player there is here hands surround sound on undecoded at all: for a screen
/// that offers it with no player at hand to ask.
pub fn passes_sound() -> bool {
    cfg!(not(target_arch = "wasm32"))
}

/// Makes the player, which tells `says` what happens. `silent` is for a scripted run: no
/// audio device is opened at all.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn engine(
    silent: bool,
    says: impl FnMut(PlayerEvent) + Send + 'static,
) -> player::Result<Engine> {
    if silent {
        Engine::without_output(says)
    } else {
        Engine::new(says)
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn engine(
    _: bool,
    says: impl FnMut(PlayerEvent) + Send + 'static,
) -> player::Result<Engine> {
    Engine::new(says)
}

/// Whether windows have to be opened transparent for the picture to be seen. On Wayland, on
/// Windows and in a browser the picture is below what the window draws; elsewhere the
/// setting changes nothing that matters.
pub(crate) const TRANSPARENT_WINDOW: bool = cfg!(any(
    target_os = "linux",
    target_os = "windows",
    target_arch = "wasm32"
));

/// Has the window fill the screen, or no longer.
#[cfg(not(target_arch = "wasm32"))]
pub fn toggle_fullscreen(window: &mut Window) {
    window.toggle_fullscreen();
}

/// In a browser it is the page that fills the screen: GPUI's way has its canvas alone do so,
/// which leaves the picture behind (docs/decisions/0003).
#[cfg(target_arch = "wasm32")]
pub fn toggle_fullscreen(_: &mut Window) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if document.fullscreen_element().is_some() {
        document.exit_fullscreen();
    } else if let Some(page) = document.document_element() {
        // A browser refuses this unless a press or a click led here. Then nothing happens.
        let _ = page.request_fullscreen();
    }
}

/// Whether there is such a thing here as filling the screen, and not: a page inside an
/// app that has the whole screen already is not given it by the app, nor a page on a phone
/// of Apple's.
pub(crate) fn can_fullscreen() -> bool {
    #[cfg(target_arch = "wasm32")]
    let can = web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.fullscreen_enabled());
    #[cfg(not(target_arch = "wasm32"))]
    let can = true;
    can
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn is_fullscreen(window: &Window) -> bool {
    window.is_fullscreen()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn is_fullscreen(_: &Window) -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.fullscreen_element().is_some())
}

pub(crate) use platform::Picture;

#[cfg(target_os = "macos")]
mod platform {
    use super::{AnyElement, App, Engine as MpvPlayer, Window};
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
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{AnyElement, App, Engine as MpvPlayer, Window};
    use player::{Player as _, VideoSurface};
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

    pub(crate) enum Picture {
        /// A surface of the player's below the window's.
        Wayland(Box<player_mpv::WaylandVideo>),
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
                    Ok(Self::Wayland(Box::new(video)))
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

        /// Has the display kept on while the window shows, or no longer. Says whether it
        /// is: the compositor may have no way to be asked.
        pub(crate) fn keep_awake(&mut self, on: bool) -> bool {
            match self {
                Self::Wayland(video) => video.keep_awake(on),
                // ponytail: nothing on X11, where the display sleeps as it would. The screen
                // saver's D-Bus interface is the way there.
                Self::X11 => false,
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
    }
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use super::{AnyElement, App, Engine, Window};
    use player::{Player as _, VideoSurface};

    /// The player's element in the page, under the window's canvas.
    pub(crate) struct Picture;

    impl Picture {
        pub(crate) fn attach(
            player: &mut Engine,
            _: &mut Window,
            _: &mut App,
        ) -> Result<Self, String> {
            player
                .attach_surface(VideoSurface::Dom)
                .map_err(|error| error.to_string())?;
            Ok(Self)
        }

        pub(crate) fn element(&self) -> Option<AnyElement> {
            None
        }

        /// The canvas has to be clear where the picture is.
        pub(crate) fn shows_through_the_window(&self) -> bool {
            true
        }

        /// The page keeps the element the size of the window.
        pub(crate) fn sync(&self, _: &Window) {}

        /// A browser does not say.
        pub(crate) fn frames_drawn(&self) -> Option<u64> {
            None
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{AnyElement, App, Engine as MpvPlayer, Window};
    use player::{Player as _, VideoSurface};

    /// A child window of mpv's. What the window draws goes above its child windows where
    /// GPUI is built to put it there, and then the controls show over the picture; as GPUI
    /// comes, it goes behind them, and the picture covers the controls as on X11
    /// (docs/decisions/0005, 0060).
    pub(crate) struct Picture;

    impl Picture {
        /// Makes the player's video output for this window.
        pub(crate) fn attach(
            player: &mut MpvPlayer,
            window: &mut Window,
            _: &mut App,
        ) -> Result<Self, String> {
            let surface = VideoSurface::Win32 {
                window: crate::shot::hwnd(window)?,
            };
            player
                .attach_surface(surface)
                .map_err(|error| error.to_string())?;
            Ok(Self)
        }

        pub(crate) fn element(&self) -> Option<AnyElement> {
            None
        }

        /// The window paints nothing where the picture is: the picture is seen through what
        /// it draws when that is above it, and covers it anyway when it is not.
        pub(crate) fn shows_through_the_window(&self) -> bool {
            true
        }

        /// mpv keeps its child the size of the window by itself.
        pub(crate) fn sync(&self, _: &Window) {}

        /// mpv presents by itself there.
        pub(crate) fn frames_drawn(&self) -> Option<u64> {
            None
        }
    }
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "windows",
    target_arch = "wasm32"
)))]
mod platform {
    use super::{AnyElement, App, Engine as MpvPlayer, Window};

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
    }
}
