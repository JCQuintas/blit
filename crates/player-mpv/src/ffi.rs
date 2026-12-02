//! The part of libmpv's client API this crate uses, and the only place with `unsafe`.
//!
//! Hand-written against `mpv/client.h` (docs/decisions/0011). Constants and struct layouts were
//! read from the header of mpv 0.42 (client API 2.6); nothing used here has changed within
//! client API 2.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_ulong, c_void},
    ptr::NonNull,
};

#[repr(C)]
struct mpv_handle {
    _private: [u8; 0],
}

#[repr(C)]
struct mpv_event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct mpv_event_property {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct mpv_event_end_file {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

const FORMAT_NONE: c_int = 0;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;

const EVENT_SHUTDOWN: c_int = 1;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const EVENT_VIDEO_RECONFIG: c_int = 17;
const EVENT_SEEK: c_int = 20;
const EVENT_PLAYBACK_RESTART: c_int = 21;
const EVENT_PROPERTY_CHANGE: c_int = 22;

const END_FILE_REASON_EOF: c_int = 0;
const END_FILE_REASON_STOP: c_int = 2;
const END_FILE_REASON_QUIT: c_int = 3;
const END_FILE_REASON_ERROR: c_int = 4;

#[link(name = "mpv")]
unsafe extern "C" {
    fn mpv_client_api_version() -> c_ulong;
    fn mpv_create() -> *mut mpv_handle;
    fn mpv_initialize(ctx: *mut mpv_handle) -> c_int;
    fn mpv_terminate_destroy(ctx: *mut mpv_handle);
    fn mpv_set_option_string(
        ctx: *mut mpv_handle,
        name: *const c_char,
        data: *const c_char,
    ) -> c_int;
    fn mpv_set_property_string(
        ctx: *mut mpv_handle,
        name: *const c_char,
        data: *const c_char,
    ) -> c_int;
    fn mpv_get_property_string(ctx: *mut mpv_handle, name: *const c_char) -> *mut c_char;
    fn mpv_get_property(
        ctx: *mut mpv_handle,
        name: *const c_char,
        format: c_int,
        data: *mut c_void,
    ) -> c_int;
    fn mpv_free(data: *mut c_void);
    fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int;
    fn mpv_observe_property(
        ctx: *mut mpv_handle,
        userdata: u64,
        name: *const c_char,
        format: c_int,
    ) -> c_int;
    fn mpv_wait_event(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
    fn mpv_wakeup(ctx: *mut mpv_handle);
    fn mpv_error_string(error: c_int) -> *const c_char;
}

/// How an observed property's value is delivered.
#[derive(Clone, Copy)]
pub(crate) enum Watch {
    Flag,
    Double,
    /// Only the fact that it changed.
    Change,
}

pub(crate) enum Value {
    Flag(bool),
    Double(f64),
    /// Changed, with no value asked for or none available right now.
    None,
}

pub(crate) enum EndReason {
    Eof,
    Stopped,
    /// With mpv's description of what went wrong.
    Error(String),
    /// A playlist or redirect was expanded; the next entry follows.
    Redirect,
}

pub(crate) enum Event {
    /// Nothing happened within the timeout, or [`Core::wakeup`] was called.
    None,
    Shutdown,
    FileLoaded,
    EndFile(EndReason),
    Seek,
    PlaybackRestart,
    VideoReconfig,
    /// An observed property changed; `id` is what was given to [`Core::observe`].
    Property {
        id: u64,
        value: Value,
    },
    Other,
}

/// (major, minor) of the client API the loaded libmpv was built with.
#[allow(
    clippy::useless_conversion,
    reason = "a C `unsigned long` is 64 bits here but 32 on Windows"
)]
pub(crate) fn client_api_version() -> (u64, u64) {
    // SAFETY: no arguments, no preconditions.
    let version = u64::from(unsafe { mpv_client_api_version() });
    (version >> 16, version & 0xffff)
}

/// An initialized mpv core. Dropping it shuts the core down.
pub(crate) struct Core(NonNull<mpv_handle>);

// SAFETY: the client API is documented as thread-safe: every function may be called from any
// thread on the same handle. The one exception is kept by this crate's design: `wait_event` is
// only ever called from the event thread.
unsafe impl Send for Core {}
// SAFETY: as above.
unsafe impl Sync for Core {}

fn c_string(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| format!("{text:?} contains a NUL byte"))
}

fn describe(code: c_int) -> String {
    // SAFETY: returns a pointer to a static string for every input.
    unsafe { CStr::from_ptr(mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

fn check(what: &str, code: c_int) -> Result<(), String> {
    if code < 0 {
        Err(format!("mpv: {what}: {}", describe(code)))
    } else {
        Ok(())
    }
}

impl Core {
    /// Creates a core, applies `options`, and initializes it.
    pub(crate) fn new(options: &[(&str, &str)]) -> Result<Self, String> {
        // SAFETY: no preconditions; null is the error return.
        let handle = NonNull::new(unsafe { mpv_create() }).ok_or(
            "mpv: could not create a player (is LC_NUMERIC set to something other than C?)",
        )?;
        // From here on dropping `core` destroys the handle, also on the error paths.
        let core = Self(handle);
        for (name, value) in options {
            let (c_name, c_value) = (c_string(name)?, c_string(value)?);
            // SAFETY: valid handle, NUL-terminated strings that outlive the call.
            check(name, unsafe {
                mpv_set_option_string(core.0.as_ptr(), c_name.as_ptr(), c_value.as_ptr())
            })?;
        }
        // SAFETY: valid handle, not yet initialized.
        check("initialize", unsafe { mpv_initialize(core.0.as_ptr()) })?;
        Ok(core)
    }

    pub(crate) fn command(&self, args: &[&str]) -> Result<(), String> {
        let owned = args
            .iter()
            .map(|arg| c_string(arg))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers: Vec<*const c_char> = owned.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: valid handle; a null-terminated array of NUL-terminated strings, all alive
        // until the call returns. mpv does not keep or write through the pointers.
        check(args.first().copied().unwrap_or("command"), unsafe {
            mpv_command(self.0.as_ptr(), pointers.as_mut_ptr())
        })
    }

    pub(crate) fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let (c_name, c_value) = (c_string(name)?, c_string(value)?);
        // SAFETY: valid handle, NUL-terminated strings that outlive the call.
        check(name, unsafe {
            mpv_set_property_string(self.0.as_ptr(), c_name.as_ptr(), c_value.as_ptr())
        })
    }

    /// `None` when the property is unavailable, e.g. `duration` with nothing loaded.
    pub(crate) fn get_string(&self, name: &str) -> Option<String> {
        let c_name = c_string(name).ok()?;
        // SAFETY: valid handle and string. A non-null result is a NUL-terminated string owned
        // by us until handed to `mpv_free`.
        let raw = unsafe { mpv_get_property_string(self.0.as_ptr(), c_name.as_ptr()) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: non-null, NUL-terminated, valid until freed below.
        let value = unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `raw` came from mpv and is not used again.
        unsafe { mpv_free(raw.cast()) };
        Some(value)
    }

    pub(crate) fn get_f64(&self, name: &str) -> Option<f64> {
        let c_name = c_string(name).ok()?;
        let mut value = 0f64;
        // SAFETY: valid handle and string; for FORMAT_DOUBLE mpv writes one `double` to `data`.
        let code = unsafe {
            mpv_get_property(
                self.0.as_ptr(),
                c_name.as_ptr(),
                FORMAT_DOUBLE,
                (&raw mut value).cast(),
            )
        };
        (code >= 0).then_some(value)
    }

    /// Asks for a property change event with `id` whenever `name` changes.
    pub(crate) fn observe(&self, id: u64, name: &str, watch: Watch) -> Result<(), String> {
        let c_name = c_string(name)?;
        let format = match watch {
            Watch::Flag => FORMAT_FLAG,
            Watch::Double => FORMAT_DOUBLE,
            Watch::Change => FORMAT_NONE,
        };
        // SAFETY: valid handle and string.
        check(name, unsafe {
            mpv_observe_property(self.0.as_ptr(), id, c_name.as_ptr(), format)
        })
    }

    /// Waits up to `timeout` seconds for the next event. Must only be called from one thread.
    pub(crate) fn wait_event(&self, timeout: f64) -> Event {
        // SAFETY: valid handle. The result is never null and stays valid until the next call
        // on this handle, which cannot happen while `event` is in use: one thread calls this.
        let event = unsafe { &*mpv_wait_event(self.0.as_ptr(), timeout) };
        match event.event_id {
            0 => Event::None,
            EVENT_SHUTDOWN => Event::Shutdown,
            EVENT_FILE_LOADED => Event::FileLoaded,
            EVENT_SEEK => Event::Seek,
            EVENT_PLAYBACK_RESTART => Event::PlaybackRestart,
            EVENT_VIDEO_RECONFIG => Event::VideoReconfig,
            EVENT_END_FILE => {
                // SAFETY: for this event id `data` points to an `mpv_event_end_file`.
                let end = unsafe { &*event.data.cast::<mpv_event_end_file>() };
                Event::EndFile(match end.reason {
                    END_FILE_REASON_EOF => EndReason::Eof,
                    END_FILE_REASON_STOP | END_FILE_REASON_QUIT => EndReason::Stopped,
                    END_FILE_REASON_ERROR => EndReason::Error(describe(end.error)),
                    _ => EndReason::Redirect,
                })
            }
            EVENT_PROPERTY_CHANGE => {
                // SAFETY: for this event id `data` points to an `mpv_event_property`.
                let property = unsafe { &*event.data.cast::<mpv_event_property>() };
                let value = match property.format {
                    // SAFETY: for FORMAT_FLAG `data` points to an `int`.
                    FORMAT_FLAG => Value::Flag(unsafe { *property.data.cast::<c_int>() } != 0),
                    // SAFETY: for FORMAT_DOUBLE `data` points to a `double`.
                    FORMAT_DOUBLE => Value::Double(unsafe { *property.data.cast::<f64>() }),
                    _ => Value::None,
                };
                Event::Property {
                    id: event.reply_userdata,
                    value,
                }
            }
            _ => Event::Other,
        }
    }

    /// Makes a pending or the next [`Core::wait_event`] return at once.
    pub(crate) fn wakeup(&self) {
        // SAFETY: valid handle; documented as callable from any thread.
        unsafe { mpv_wakeup(self.0.as_ptr()) };
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // SAFETY: valid handle, and the last use of it: `Core` is not `Clone`, and whoever
        // shares it (an `Arc`) has let go.
        unsafe { mpv_terminate_destroy(self.0.as_ptr()) };
    }
}
