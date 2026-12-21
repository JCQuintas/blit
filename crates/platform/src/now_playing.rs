//! What plays, told to the system, and the system's keys for it.
//!
//! Every system has a place that shows what plays and takes play, pause and the rest for it,
//! from the keyboard's media keys, a headset, a lock screen: Now Playing on macOS, MPRIS on
//! Linux, the media transport controls on Windows, and for a page what its browser makes of
//! the page's media session. [`NowPlaying`] is this program's entry there for as long as it
//! lives.

use std::time::Duration;

/// What the system asks for, from a media key or from controls of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    /// To this place in what plays.
    To(Duration),
    /// A step back or on, this far where the system says how far.
    Step {
        forward: bool,
        by: Option<Duration>,
    },
}

/// What plays, as the system is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub title: String,
    pub duration: Option<Duration>,
    pub position: Duration,
    pub paused: bool,
}

/// How far the place has to move before the system is told again. It counts on by itself
/// where it shows a clock; where it is asked instead (MPRIS), this is how stale its answer
/// gets.
const TOLD_EVERY: Duration = Duration::from_secs(1);

/// This program's entry among what plays on the system. Dropping it takes the entry away.
pub struct NowPlaying {
    #[cfg(not(target_arch = "wasm32"))]
    controls: Option<souvlaki::MediaControls>,
    #[cfg(target_arch = "wasm32")]
    controls: Option<web::Session>,
    told: Option<Told>,
}

impl NowPlaying {
    /// `pressed` hears what the system asks for, on a thread of the system's choosing.
    /// `window` is the program's window as its system knows it, for the one system that
    /// asks whose the entry is: Windows, by the window's handle (`HWND`). Without it
    /// nothing is held there, and nobody else looks at it.
    pub fn new(window: Option<isize>, pressed: impl Fn(Pressed) + Send + 'static) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = window;
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            controls: native::controls(window, pressed),
            #[cfg(target_arch = "wasm32")]
            controls: web::Session::take(pressed),
            told: None,
        }
    }

    /// Whether the system has the entry. `false` on a system this is not built for, where
    /// there is nothing to tell (a Linux session without a bus, a browser without media
    /// sessions), and once telling failed.
    pub fn holds(&self) -> bool {
        self.controls.is_some()
    }

    /// Says what plays now, or that nothing does. The system hears of it only when something
    /// changed: what plays, whether it is paused, or the place by a second or more.
    pub fn tell(&mut self, now: Option<&Told>) {
        let (what, state) = changes(self.told.as_ref(), now);
        if !what && !state {
            return;
        }
        self.told = now.cloned();
        #[cfg(target_arch = "wasm32")]
        if let Some(session) = &self.controls {
            session.tell(now, what);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(controls) = &mut self.controls
            && native::tell(controls, now, what).is_err()
        {
            // Whoever was listening is gone; there is nobody to tell from here on.
            self.controls = None;
        }
    }
}

impl Drop for NowPlaying {
    fn drop(&mut self) {
        // What was told last would stay listed on a system that keeps it by itself.
        self.tell(None);
    }
}

/// Whether what plays changed, and whether its state did: paused or not, and where it is.
fn changes(last: Option<&Told>, now: Option<&Told>) -> (bool, bool) {
    match (last, now) {
        (None, None) => (false, false),
        (Some(last), Some(now)) => {
            let what = last.title != now.title || last.duration != now.duration;
            let moved = last.position.abs_diff(now.position) >= TOLD_EVERY;
            (what, what || moved || last.paused != now.paused)
        }
        _ => (true, true),
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{Pressed, Told};
    use crate::js::{call, part, set};
    use js_sys::{Array, Function, Object, Reflect};
    use std::{rc::Rc, time::Duration};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};

    /// What a browser may ask of a page that plays something, by the names it has for that.
    const ASKED: [&str; 8] = [
        "play",
        "pause",
        "nexttrack",
        "previoustrack",
        "stop",
        "seekto",
        "seekbackward",
        "seekforward",
    ];

    /// The page's media session (`navigator.mediaSession`), with this program's ears on it.
    pub(super) struct Session {
        session: JsValue,
        /// Kept for as long as the browser may call them.
        _heard: Vec<Closure<dyn FnMut(JsValue)>>,
    }

    impl Session {
        pub(super) fn take(pressed: impl Fn(Pressed) + 'static) -> Option<Self> {
            // Not every browser has one.
            let session = part(&web_sys::window()?.navigator(), "mediaSession")?;
            let pressed = Rc::new(pressed);
            let heard = ASKED.map(|action| {
                let pressed = pressed.clone();
                let heard = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                    // Seconds, where the browser says where to or how far.
                    let time = |name: &str| {
                        let seconds = Reflect::get(&details, &name.into()).ok()?.as_f64()?;
                        Duration::try_from_secs_f64(seconds).ok()
                    };
                    pressed(match action {
                        "play" => Pressed::Play,
                        "pause" => Pressed::Pause,
                        "nexttrack" => Pressed::Next,
                        "previoustrack" => Pressed::Previous,
                        "stop" => Pressed::Stop,
                        "seekto" => match time("seekTime") {
                            Some(to) => Pressed::To(to),
                            None => return,
                        },
                        _ => Pressed::Step {
                            forward: action == "seekforward",
                            by: time("seekOffset"),
                        },
                    });
                });
                // A browser throws at a name it does not know; then that one is not heard.
                let ear: &JsValue = heard.as_ref();
                call(&session, "setActionHandler", &[action.into(), ear.clone()]);
                heard
            });
            Some(Self {
                session,
                _heard: heard.into(),
            })
        }

        pub(super) fn tell(&self, now: Option<&Told>, what: bool) {
            let Some(now) = now else {
                set(&self.session, "metadata", &JsValue::NULL);
                return set(&self.session, "playbackState", &"none".into());
            };
            if what {
                let said = Object::new();
                set(&said, "title", &now.title.as_str().into());
                let maker = Reflect::get(&js_sys::global(), &"MediaMetadata".into());
                let maker = maker
                    .ok()
                    .and_then(|maker| maker.dyn_into::<Function>().ok());
                let made =
                    maker.and_then(|maker| Reflect::construct(&maker, &Array::of1(&said)).ok());
                if let Some(made) = made {
                    set(&self.session, "metadata", &made);
                }
            }
            let state = if now.paused { "paused" } else { "playing" };
            set(&self.session, "playbackState", &state.into());
            // A browser throws at a place after the end, and at a length that is none.
            if let Some(length) = now.duration.filter(|length| !length.is_zero()) {
                let place = Object::new();
                set(&place, "duration", &length.as_secs_f64().into());
                set(
                    &place,
                    "position",
                    &now.position.min(length).as_secs_f64().into(),
                );
                call(&self.session, "setPositionState", &[place.into()]);
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            for action in ASKED {
                call(
                    &self.session,
                    "setActionHandler",
                    &[action.into(), JsValue::NULL],
                );
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{Pressed, Told};
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };

    /// The program's name as the system shows it and as a bus knows it: "Blitfin" and
    /// "blitfin", after the file that runs.
    fn names() -> (String, String) {
        let file = std::env::current_exe().ok();
        let stem = file.as_deref().and_then(|file| file.file_stem()?.to_str());
        // A bus takes letters, digits and underscores in a name.
        let plain: String = stem
            .unwrap_or("player")
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_lowercase();
        let plain = if plain.is_empty() {
            "player".to_owned()
        } else {
            plain
        };
        let mut shown = plain.clone();
        if let Some(first) = shown.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        (shown, plain)
    }

    /// Whether this session has a bus to be listed on. Without one, the thread that would
    /// serve it fails loudly, so it is not started.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn has_somewhere() -> bool {
        let named = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some_and(|at| !at.is_empty());
        let usual = std::env::var_os("XDG_RUNTIME_DIR")
            .is_some_and(|runtime| std::path::Path::new(&runtime).join("bus").exists());
        named || usual
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    fn has_somewhere() -> bool {
        true
    }

    pub(super) fn controls(
        window: Option<isize>,
        pressed: impl Fn(Pressed) + Send + 'static,
    ) -> Option<MediaControls> {
        // On Windows the library panics when it is given no window.
        if !has_somewhere() || (cfg!(target_os = "windows") && window.is_none()) {
            return None;
        }
        let (shown, plain) = names();
        // Two of this program at once each need a name of their own on a bus.
        let on_a_bus = format!("{plain}.instance{}", std::process::id());
        let mut controls = MediaControls::new(PlatformConfig {
            display_name: &shown,
            dbus_name: &on_a_bus,
            hwnd: window.map(|window| window as *mut std::ffi::c_void),
        })
        .ok()?;
        controls
            .attach(move |event| {
                if let Some(asked) = read(event) {
                    pressed(asked);
                }
            })
            .ok()?;
        Some(controls)
    }

    fn read(event: MediaControlEvent) -> Option<Pressed> {
        use MediaControlEvent as Event;
        let forward = |direction| direction == SeekDirection::Forward;
        Some(match event {
            Event::Play => Pressed::Play,
            Event::Pause => Pressed::Pause,
            Event::Toggle => Pressed::Toggle,
            Event::Next => Pressed::Next,
            Event::Previous => Pressed::Previous,
            Event::Stop => Pressed::Stop,
            Event::SetPosition(MediaPosition(to)) => Pressed::To(to),
            Event::Seek(direction) => Pressed::Step {
                forward: forward(direction),
                by: None,
            },
            Event::SeekBy(direction, by) => Pressed::Step {
                forward: forward(direction),
                by: Some(by),
            },
            // The volume, an address to open, coming to the front and quitting are not
            // taken from here.
            _ => return None,
        })
    }

    pub(super) fn tell(
        controls: &mut MediaControls,
        now: Option<&Told>,
        what: bool,
    ) -> Result<(), souvlaki::Error> {
        let Some(now) = now else {
            return controls.set_playback(MediaPlayback::Stopped);
        };
        if what {
            controls.set_metadata(MediaMetadata {
                title: Some(&now.title),
                duration: now.duration,
                ..MediaMetadata::default()
            })?;
        }
        // After what plays: on macOS that starts what is shown over, the place included.
        let progress = Some(MediaPosition(now.position));
        controls.set_playback(if now.paused {
            MediaPlayback::Paused { progress }
        } else {
            MediaPlayback::Playing { progress }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_is_told_only_of_what_changed() {
        let at = |seconds: u64, paused: bool| Told {
            title: "Film".to_owned(),
            duration: Some(Duration::from_secs(600)),
            position: Duration::from_secs(seconds),
            paused,
        };
        let start = at(10, false);
        assert_eq!(changes(None, None), (false, false));
        assert_eq!(changes(None, Some(&start)), (true, true));
        assert_eq!(changes(Some(&start), None), (true, true));
        assert_eq!(changes(Some(&start), Some(&start)), (false, false));

        // The place alone, by less than a second and by more, either way.
        let little = Told {
            position: Duration::from_millis(10_900),
            ..start.clone()
        };
        assert_eq!(changes(Some(&start), Some(&little)), (false, false));
        assert_eq!(changes(Some(&start), Some(&at(11, false))), (false, true));
        assert_eq!(changes(Some(&start), Some(&at(2, false))), (false, true));
        // Paused where it is.
        assert_eq!(changes(Some(&start), Some(&at(10, true))), (false, true));
        // Something else, or its length known at last.
        let other = Told {
            title: "Other".to_owned(),
            ..start.clone()
        };
        assert_eq!(changes(Some(&start), Some(&other)), (true, true));
        let unknown = Told {
            duration: None,
            ..start.clone()
        };
        assert_eq!(changes(Some(&unknown), Some(&start)), (true, true));
    }
}
