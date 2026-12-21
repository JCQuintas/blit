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
    #[cfg(target_os = "windows")]
    request: windows::Request,
    #[cfg(target_arch = "wasm32")]
    lock: web::Lock,
}

impl KeepAwake {
    /// `reason` is for whoever looks at what keeps the machine awake (`pmset -g assertions` on
    /// macOS shows it, `powercfg /requests` on Windows).
    // On Linux the desktop is asked over the session's message bus, whatever the window
    // system; under Wayland the compositor is asked as well, for the window's surface, which
    // the picture has (`player_mpv::WaylandVideo::keep_awake`).
    // In a browser the page asks for a wake lock, which has no reason to give.
    // On Windows the system is asked with a power request (docs/decisions/0060).
    pub fn new(reason: &str) -> Self {
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        let _ = reason;
        Self {
            #[cfg(target_os = "macos")]
            activity: macos::Activity::begin(reason),
            #[cfg(target_os = "linux")]
            asked: linux::Asked::begin(reason),
            #[cfg(target_os = "windows")]
            request: windows::Request::begin(reason),
            #[cfg(target_arch = "wasm32")]
            lock: web::Lock::ask(),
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
        #[cfg(target_os = "windows")]
        return self.request.holds();
        #[cfg(target_arch = "wasm32")]
        return self.lock.holds();
        #[cfg(not(any(
            target_os = "macos",
            target_os = "linux",
            target_os = "windows",
            target_arch = "wasm32"
        )))]
        false
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use crate::js::{call, part};
    use js_sys::{Promise, Reflect};
    use std::{cell::RefCell, rc::Rc};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};

    /// What the browser gave, once it has; `None` again once it is given back. The browser
    /// answers in its own time, and may be answering still when nobody wants it any more.
    #[derive(Default)]
    struct Given {
        sentinel: Option<JsValue>,
        unwanted: bool,
    }

    /// The page's hold on the display (the Screen Wake Lock API). A browser takes it back
    /// when the page is hidden, so it is asked for again whenever the page shows again.
    pub(super) struct Lock {
        given: Rc<RefCell<Given>>,
        shown: Closure<dyn FnMut()>,
    }

    fn document() -> Option<JsValue> {
        web_sys::window().and_then(|window| part(&window, "document"))
    }

    /// Asks the browser. Not every browser has it, and none has it for a page that came
    /// over plain HTTP from another machine.
    fn request(given: &Rc<RefCell<Given>>) {
        let asked = web_sys::window()
            .and_then(|window| part(&window.navigator(), "wakeLock"))
            .and_then(|locks| call(&locks, "request", &["screen".into()]))
            .and_then(|asked| asked.dyn_into::<Promise>().ok());
        let Some(asked) = asked else {
            return;
        };
        let given = given.clone();
        wasm_bindgen_futures::spawn_local(async move {
            // Refused when the page is not showing, or the battery is low.
            let Ok(sentinel) = wasm_bindgen_futures::JsFuture::from(asked).await else {
                return;
            };
            let mut given = given.borrow_mut();
            if given.unwanted {
                call(&sentinel, "release", &[]);
            } else if let Some(before) = given.sentinel.replace(sentinel) {
                // One that the browser took back already, as a rule; giving that back
                // again does nothing.
                call(&before, "release", &[]);
            }
        });
    }

    impl Lock {
        pub(super) fn ask() -> Self {
            let given = Rc::new(RefCell::new(Given::default()));
            request(&given);
            let shown = {
                let given = given.clone();
                Closure::<dyn FnMut()>::new(move || {
                    let showing = document()
                        .and_then(|page| Reflect::get(&page, &"visibilityState".into()).ok())
                        .and_then(|state| state.as_string());
                    if showing.as_deref() == Some("visible") {
                        request(&given);
                    }
                })
            };
            if let Some(page) = document() {
                let heard = ["visibilitychange".into(), shown.as_ref().clone()];
                call(&page, "addEventListener", &heard);
            }
            Self { given, shown }
        }

        pub(super) fn holds(&self) -> bool {
            let given = self.given.borrow();
            // The browser says on what it gave whether it took it back.
            given.sentinel.as_ref().is_some_and(|sentinel| {
                Reflect::get(sentinel, &"released".into()).ok() != Some(JsValue::TRUE)
            })
        }
    }

    impl Drop for Lock {
        fn drop(&mut self) {
            if let Some(page) = document() {
                let heard = ["visibilitychange".into(), self.shown.as_ref().clone()];
                call(&page, "removeEventListener", &heard);
            }
            let mut given = self.given.borrow_mut();
            given.unwanted = true;
            if let Some(sentinel) = given.sentinel.take() {
                call(&sentinel, "release", &[]);
            }
        }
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

#[cfg(target_os = "windows")]
mod windows {
    //! A power request (`PowerCreateRequest`): what the system itself lists as keeping the
    //! display on, with the reason, for `powercfg /requests` to show. Not
    //! `SetThreadExecutionState`, which belongs to the thread that called it and says no
    //! reason.

    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE},
            System::{
                Power::{
                    PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired,
                    PowerRequestSystemRequired, PowerSetRequest,
                },
                Threading::{
                    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
                },
            },
        },
        core::PWSTR,
    };

    /// A request made of the system, taken back when dropped. `None` where the system would
    /// not have it.
    pub(super) struct Request(Option<HANDLE>);

    impl Request {
        pub(super) fn begin(reason: &str) -> Self {
            // A reason with a NUL in it is cut there; it is only a label. The system reads
            // it in UTF-16, to a zero.
            let reason = reason.split('\0').next().unwrap_or_default();
            let mut text: Vec<u16> = reason.encode_utf16().chain([0]).collect();
            let context = REASON_CONTEXT {
                // `POWER_REQUEST_CONTEXT_VERSION`.
                Version: 0,
                Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                Reason: REASON_CONTEXT_0 {
                    SimpleReasonString: PWSTR(text.as_mut_ptr()),
                },
            };
            // SAFETY: `context` is a whole `REASON_CONTEXT` whose flags say that its reason
            // is the simple string, which points at a zero-terminated buffer that outlives
            // the call; the system copies it. What comes back is a handle of our own.
            let Ok(request) = (unsafe { PowerCreateRequest(&context) }) else {
                return Self(None);
            };
            // SAFETY: `request` is the live handle made above, and both kinds are ones a
            // request may be set for. The display is what counts; the machine staying up
            // with it is asked for as well and not waited on.
            let held = unsafe {
                let _ = PowerSetRequest(request, PowerRequestSystemRequired);
                PowerSetRequest(request, PowerRequestDisplayRequired).is_ok()
            };
            if held {
                return Self(Some(request));
            }
            // SAFETY: the handle is ours and is used no more.
            let _ = unsafe { CloseHandle(request) };
            Self(None)
        }

        pub(super) fn holds(&self) -> bool {
            self.0.is_some()
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            if let Some(request) = self.0.take() {
                // SAFETY: the handle `PowerCreateRequest` gave, taken out so this runs once
                // for it: what was set is cleared, then the handle closed.
                unsafe {
                    let _ = PowerClearRequest(request, PowerRequestDisplayRequired);
                    let _ = PowerClearRequest(request, PowerRequestSystemRequired);
                    let _ = CloseHandle(request);
                }
            }
        }
    }
}
