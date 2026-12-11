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
}

impl KeepAwake {
    /// `reason` is for whoever looks at what keeps the machine awake (`pmset -g assertions` on
    /// macOS shows it).
    // ponytail: macOS only. On Wayland it is asked for the window's surface, which the
    // picture has (`player_mpv::WaylandVideo::keep_awake`). Elsewhere nothing is held and the
    // display sleeps as it would: X11 needs the screen saver's D-Bus interface, Windows
    // SetThreadExecutionState.
    pub fn new(reason: &str) -> Self {
        #[cfg(not(target_os = "macos"))]
        let _ = reason;
        Self {
            #[cfg(target_os = "macos")]
            activity: macos::Activity::begin(reason),
        }
    }

    /// Whether anything is actually held. `false` on a platform this is not built for, and
    /// when the system would not have it.
    pub fn holds(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.activity.holds();
        #[cfg(not(target_os = "macos"))]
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
