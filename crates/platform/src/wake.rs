//! Keeping the display on while something is watched.
//!
//! A system dims and sleeps its display when nobody touches the keyboard or the pointer, which
//! is exactly what watching a film looks like. [`KeepAwake`] says otherwise for as long as it
//! lives.

/// While one of these exists, the display stays on and the machine does not go to sleep for
/// want of input. Dropping it gives that back.
pub struct KeepAwake {
    #[cfg(target_os = "macos")]
    activity: macos::Activity,
    #[cfg(target_os = "linux")]
    asked: linux::Asked,
}

impl KeepAwake {
    /// `reason` is for whoever looks at what keeps the machine awake (`pmset -g assertions` on
    /// macOS shows it).
    // On Linux the desktop is asked over the session's message bus, whatever the window
    // system; under Wayland the compositor is asked as well, for the window's surface, which
    // the picture has (`player_mpv::WaylandVideo::keep_awake`).
    // ponytail: nothing is held on Windows, which wants SetThreadExecutionState.
    pub fn new(reason: &str) -> Self {
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let _ = reason;
        Self {
            #[cfg(target_os = "macos")]
            activity: macos::Activity::begin(reason),
            #[cfg(target_os = "linux")]
            asked: linux::Asked::begin(reason),
        }
    }

    /// Whether anything is actually held. `false` on a platform this is not built for, and
    /// when the system would not have it. On Linux also until the desktop has answered,
    /// which it does in its own time.
    pub fn holds(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.activity.holds();
        #[cfg(target_os = "linux")]
        return self.asked.holds();
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        false
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use std::ffi::CString;

    /// `NSActivityIdleSystemSleepDisabled` and `NSActivityIdleDisplaySleepDisabled`.
    const NO_IDLE_SLEEP: u64 = (1 << 20) | (1 << 40);

    /// An activity begun with `NSProcessInfo`, ended when dropped.
    pub(super) struct Activity(Option<Retained<AnyObject>>);

    impl Activity {
        pub(super) fn begin(reason: &str) -> Self {
            // A reason with a NUL in it is cut there; it is only a label.
            let reason = reason.split('\0').next().unwrap_or_default();
            let Ok(reason) = CString::new(reason) else {
                return Self(None);
            };
            // SAFETY: `NSProcessInfo.processInfo` and `NSString.stringWithUTF8String:` are
            // class methods that return objects or nil, the string from a NUL-terminated
            // buffer that outlives the call. `beginActivityWithOptions:reason:` takes an
            // `NSActivityOptions` (an unsigned 64-bit integer) and an `NSString`, may be
            // called on any thread, and returns an object that stands for the activity; it is
            // retained here and released when the `Retained` is dropped.
            let token = unsafe {
                let info: Option<Retained<AnyObject>> =
                    msg_send![class!(NSProcessInfo), processInfo];
                let text: Option<Retained<AnyObject>> =
                    msg_send![class!(NSString), stringWithUTF8String: reason.as_ptr()];
                match (info, text) {
                    (Some(info), Some(text)) => {
                        msg_send![&*info, beginActivityWithOptions: NO_IDLE_SLEEP, reason: &*text]
                    }
                    _ => None,
                }
            };
            Self(token)
        }

        pub(super) fn holds(&self) -> bool {
            self.0.is_some()
        }
    }

    impl Drop for Activity {
        fn drop(&mut self) {
            if let Some(token) = self.0.take() {
                // SAFETY: `endActivity:` takes the object `beginActivityWithOptions:reason:`
                // returned, once; the token is taken out, so this cannot run twice for it.
                unsafe {
                    let info: Option<Retained<AnyObject>> =
                        msg_send![class!(NSProcessInfo), processInfo];
                    if let Some(info) = info {
                        let () = msg_send![&*info, endActivity: &*token];
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    //! The screen saver's interface on the session's message bus (`org.freedesktop.ScreenSaver`),
    //! which desktops answer on: KDE, GNOME, Xfce and others, under X11 and under Wayland.
    //! Where nobody answers, nothing is held and nothing fails.

    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    };
    use zbus::blocking::Connection;

    const NAME: &str = "org.freedesktop.ScreenSaver";
    const PATH: &str = "/org/freedesktop/ScreenSaver";

    /// What the desktop was asked, taken back when dropped.
    pub(super) struct Asked {
        held: Arc<AtomicBool>,
        /// Dropped with this, which is what the thread waits for.
        _over: mpsc::Sender<()>,
    }

    impl Asked {
        pub(super) fn begin(reason: &str) -> Self {
            let (over, wait) = mpsc::channel::<()>();
            let held = Arc::new(AtomicBool::new(false));
            let (reason, answered) = (reason.to_owned(), Arc::clone(&held));
            // Off the caller's thread: a bus may be slow to answer, or not there. And for as
            // long as this lives: a desktop forgets what was asked by whoever leaves the bus.
            let thread = std::thread::Builder::new().name("keep-awake".to_owned());
            let started = thread.spawn(move || {
                // Who asks, for whoever looks at what keeps the display on.
                let program = std::env::current_exe().ok();
                let program = program.as_ref().and_then(|path| path.file_stem());
                let program =
                    program.map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                let asked = Connection::session().and_then(|bus| {
                    let answer = bus.call_method(
                        Some(NAME),
                        PATH,
                        Some(NAME),
                        "Inhibit",
                        &(program.as_str(), reason.as_str()),
                    )?;
                    Ok((answer.body().deserialize::<u32>()?, bus))
                });
                let (cookie, bus) = match asked {
                    Ok(asked) => asked,
                    Err(problem) => {
                        log::info!("the desktop was not asked to keep the display on: {problem}");
                        return;
                    }
                };
                answered.store(true, Relaxed);
                // Until the other end is dropped.
                let _ = wait.recv();
                answered.store(false, Relaxed);
                let told = bus.call_method(Some(NAME), PATH, Some(NAME), "UnInhibit", &cookie);
                if let Err(problem) = told {
                    log::warn!("the desktop was not told the display may sleep again: {problem}");
                }
            });
            if let Err(problem) = started {
                log::warn!("no thread to ask the desktop to keep the display on: {problem}");
            }
            Self { held, _over: over }
        }

        pub(super) fn holds(&self) -> bool {
            self.held.load(Relaxed)
        }
    }
}
