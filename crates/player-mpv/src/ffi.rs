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
struct mpv_event_log_message {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    log_level: c_int,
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
const EVENT_LOG_MESSAGE: c_int = 2;
const EVENT_COMMAND_REPLY: c_int = 5;
/// `MPV_LOG_LEVEL_ERROR`; "fatal" is below it.
const LOG_LEVEL_ERROR: c_int = 20;
/// `MPV_LOG_LEVEL_WARN`; "info" and the noisier levels are above it.
const LOG_LEVEL_WARN: c_int = 30;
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

// On Windows by the name of its library alone: the compiler makes what the linker needs
// from the declarations here, so building takes no file of mpv's, and running takes
// `libmpv-2.dll` beside the program (docs/decisions/0060).
#[cfg_attr(not(target_os = "windows"), link(name = "mpv"))]
#[cfg_attr(target_os = "windows", link(name = "libmpv-2", kind = "raw-dylib"))]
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
    fn mpv_command_async(
        ctx: *mut mpv_handle,
        reply_userdata: u64,
        args: *mut *const c_char,
    ) -> c_int;
    fn mpv_observe_property(
        ctx: *mut mpv_handle,
        userdata: u64,
        name: *const c_char,
        format: c_int,
    ) -> c_int;
    fn mpv_wait_event(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
    fn mpv_wakeup(ctx: *mut mpv_handle);
    fn mpv_request_log_messages(ctx: *mut mpv_handle, min_level: *const c_char) -> c_int;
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

/// How loud something mpv said is. Its own finer levels are folded into these three.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LogLevel {
    Error,
    Warning,
    /// What mpv tells a user in passing, such as which decoder it picked.
    Remark,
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
    /// mpv said something for its log. `origin` is the part of mpv that said it.
    Log {
        level: LogLevel,
        origin: String,
        text: String,
    },
    /// An observed property changed; `id` is what was given to [`Core::observe`].
    Property {
        id: u64,
        value: Value,
    },
    /// What was sent with [`Core::command_async`] is over; if it failed, mpv's words for why.
    CommandDone(Result<(), String>),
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
    /// Creates a core, applies `options`, and initializes it. `wished` are options that not
    /// every mpv knows: one that is refused is done without.
    pub(crate) fn new(options: &[(&str, &str)], wished: &[(&str, &str)]) -> Result<Self, String> {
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
        for (name, value) in wished {
            let (c_name, c_value) = (c_string(name)?, c_string(value)?);
            // SAFETY: as above. What it answers is not looked at: an mpv that does not know
            // the option does not have what the option turns off either.
            unsafe { mpv_set_option_string(core.0.as_ptr(), c_name.as_ptr(), c_value.as_ptr()) };
        }
        // SAFETY: valid handle, not yet initialized.
        check("initialize", unsafe { mpv_initialize(core.0.as_ptr()) })?;
        Ok(core)
    }

    pub(crate) fn command(&self, args: &[&str]) -> Result<(), String> {
        self.send(args, true)
    }

    /// A command that is not waited for: for the ones that fetch something, which would hold
    /// the caller up for as long as that takes. `Ok` only says that mpv took it; how it went
    /// arrives as [`Event::CommandDone`]. mpv runs several of these side by side.
    pub(crate) fn command_async(&self, args: &[&str]) -> Result<(), String> {
        self.send(args, false)
    }

    fn send(&self, args: &[&str], wait: bool) -> Result<(), String> {
        let owned = args
            .iter()
            .map(|arg| c_string(arg))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers: Vec<*const c_char> = owned.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: valid handle; a null-terminated array of NUL-terminated strings, all alive
        // until the call returns. mpv does not keep or write through the pointers: it copies
        // what it needs before either call returns.
        check(args.first().copied().unwrap_or("command"), unsafe {
            if wait {
                mpv_command(self.0.as_ptr(), pointers.as_mut_ptr())
            } else {
                mpv_command_async(self.0.as_ptr(), 0, pointers.as_mut_ptr())
            }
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
            EVENT_COMMAND_REPLY if event.error < 0 => {
                Event::CommandDone(Err(describe(event.error)))
            }
            EVENT_COMMAND_REPLY => Event::CommandDone(Ok(())),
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
            EVENT_LOG_MESSAGE => {
                // SAFETY: for this event id `data` points to an `mpv_event_log_message`, whose
                // strings are NUL-terminated and valid until the next `mpv_wait_event`.
                let (message, origin, text) = unsafe {
                    let message = &*event.data.cast::<mpv_event_log_message>();
                    (
                        message,
                        CStr::from_ptr(message.prefix),
                        CStr::from_ptr(message.text),
                    )
                };
                Event::Log {
                    level: match message.log_level {
                        level if level <= LOG_LEVEL_ERROR => LogLevel::Error,
                        level if level <= LOG_LEVEL_WARN => LogLevel::Warning,
                        _ => LogLevel::Remark,
                    },
                    origin: origin.to_string_lossy().into_owned(),
                    text: text.to_string_lossy().into_owned(),
                }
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

    /// Asks for what mpv says as [`Event::Log`]: its warnings and errors, and with `remarks`
    /// also what it tells a user in passing (its "info" level).
    pub(crate) fn request_log(&self, remarks: bool) -> Result<(), String> {
        let level = if remarks { c"info" } else { c"warn" };
        // SAFETY: valid handle and a NUL-terminated level name.
        check("log messages", unsafe {
            mpv_request_log_messages(self.0.as_ptr(), level.as_ptr())
        })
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

/// mpv's render API (`mpv/render.h`, `render_gl.h`): mpv draws into an OpenGL framebuffer that
/// the host owns, instead of opening a window of its own.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) mod render {
    use super::{Core, check, mpv_handle};
    use std::{
        ffi::{c_char, c_int, c_void},
        ptr::{self, NonNull},
    };

    #[repr(C)]
    struct mpv_render_context {
        _private: [u8; 0],
    }

    #[repr(C)]
    struct mpv_render_param {
        kind: c_int,
        data: *mut c_void,
    }

    #[repr(C)]
    struct mpv_opengl_init_params {
        get_proc_address: Option<GetProcAddress>,
        get_proc_address_ctx: *mut c_void,
    }

    #[repr(C)]
    struct mpv_opengl_fbo {
        fbo: c_int,
        w: c_int,
        h: c_int,
        internal_format: c_int,
    }

    const PARAM_END: c_int = 0;
    const PARAM_API_TYPE: c_int = 1;
    const PARAM_OPENGL_INIT_PARAMS: c_int = 2;
    const PARAM_OPENGL_FBO: c_int = 3;
    const PARAM_FLIP_Y: c_int = 4;
    const PARAM_WL_DISPLAY: c_int = 9;

    /// Looks up an OpenGL function by name.
    pub(crate) type GetProcAddress =
        unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;
    /// Called by mpv, on any of its threads, when there is a new frame to draw.
    pub(crate) type UpdateCallback = unsafe extern "C" fn(*mut c_void);

    #[link(name = "mpv")]
    unsafe extern "C" {
        fn mpv_render_context_create(
            res: *mut *mut mpv_render_context,
            mpv: *mut mpv_handle,
            params: *mut mpv_render_param,
        ) -> c_int;
        fn mpv_render_context_set_update_callback(
            ctx: *mut mpv_render_context,
            callback: Option<UpdateCallback>,
            callback_ctx: *mut c_void,
        );
        fn mpv_render_context_render(
            ctx: *mut mpv_render_context,
            params: *mut mpv_render_param,
        ) -> c_int;
        fn mpv_render_context_report_swap(ctx: *mut mpv_render_context);
        fn mpv_render_context_free(ctx: *mut mpv_render_context);
    }

    /// A render context for one core. It does not free itself: [`RenderContext::free`] has to be
    /// called, with the OpenGL context current, before the core goes away.
    pub(crate) struct RenderContext(NonNull<mpv_render_context>);

    // SAFETY: the render API may be used from any thread, as long as calls that touch OpenGL
    // happen with the context current, which the `unsafe` methods below demand of their caller.
    unsafe impl Send for RenderContext {}

    impl RenderContext {
        /// `lookup` is handed to `get_proc_address` on every call. `wayland_display`, a
        /// `wl_display`, lets mpv decode on the GPU there (its VAAPI interop needs the display).
        ///
        /// # Safety
        /// The OpenGL context mpv is to draw with must be current on this thread;
        /// `get_proc_address` must resolve its functions, and `lookup` must be what it expects
        /// and stay valid until the context is freed. `wayland_display`, if given, must be a
        /// live `wl_display` for as long as the context exists.
        pub(crate) unsafe fn new_opengl(
            core: &Core,
            get_proc_address: GetProcAddress,
            lookup: *mut c_void,
            wayland_display: Option<NonNull<c_void>>,
        ) -> Result<Self, String> {
            let mut init = mpv_opengl_init_params {
                get_proc_address: Some(get_proc_address),
                get_proc_address_ctx: lookup,
            };
            // Without a display the list simply ends one entry earlier.
            let (display_kind, display) = match wayland_display {
                Some(display) => (PARAM_WL_DISPLAY, display.as_ptr()),
                None => (PARAM_END, ptr::null_mut()),
            };
            let mut params = [
                mpv_render_param {
                    kind: PARAM_API_TYPE,
                    data: c"opengl".as_ptr().cast_mut().cast(),
                },
                mpv_render_param {
                    kind: PARAM_OPENGL_INIT_PARAMS,
                    data: (&raw mut init).cast(),
                },
                mpv_render_param {
                    kind: display_kind,
                    data: display,
                },
                mpv_render_param {
                    kind: PARAM_END,
                    data: ptr::null_mut(),
                },
            ];
            let mut context = ptr::null_mut();
            // SAFETY: valid core handle; `params` is terminated and its pointers outlive the
            // call; the caller vouches for the OpenGL context.
            let code = unsafe {
                mpv_render_context_create(&raw mut context, core.0.as_ptr(), params.as_mut_ptr())
            };
            check("render context", code)?;
            NonNull::new(context)
                .map(Self)
                .ok_or_else(|| "mpv: no render context".to_owned())
        }

        /// `callback` must only wake something up: it may not call back into mpv.
        ///
        /// # Safety
        /// `context` must stay valid for as long as the callback is set.
        pub(crate) unsafe fn set_update_callback(
            &self,
            callback: Option<UpdateCallback>,
            context: *mut c_void,
        ) {
            // SAFETY: valid render context; the caller vouches for `context`.
            unsafe { mpv_render_context_set_update_callback(self.0.as_ptr(), callback, context) };
        }

        /// Draws the current frame into `framebuffer`, upside down as OpenGL has it. Blocks
        /// until the frame is due.
        ///
        /// # Safety
        /// The OpenGL context given at creation must be current, and `framebuffer` must be a
        /// framebuffer of at least `width` by `height` pixels in it.
        pub(crate) unsafe fn render(&self, framebuffer: c_int, width: c_int, height: c_int) {
            let mut target = mpv_opengl_fbo {
                fbo: framebuffer,
                w: width,
                h: height,
                internal_format: 0,
            };
            let mut flip_y: c_int = 1;
            let mut params = [
                mpv_render_param {
                    kind: PARAM_OPENGL_FBO,
                    data: (&raw mut target).cast(),
                },
                mpv_render_param {
                    kind: PARAM_FLIP_Y,
                    data: (&raw mut flip_y).cast(),
                },
                mpv_render_param {
                    kind: PARAM_END,
                    data: ptr::null_mut(),
                },
            ];
            // SAFETY: valid render context; `params` is terminated and its pointers outlive the
            // call; the caller vouches for the OpenGL state. A failed draw leaves the old
            // picture, which is all that could be done about it here.
            unsafe { mpv_render_context_render(self.0.as_ptr(), params.as_mut_ptr()) };
        }

        /// Tells mpv the frame just drawn is on screen, for its timing.
        pub(crate) fn report_swap(&self) {
            // SAFETY: valid render context; touches no OpenGL state.
            unsafe { mpv_render_context_report_swap(self.0.as_ptr()) };
        }

        /// # Safety
        /// The OpenGL context given at creation must be current.
        pub(crate) unsafe fn free(self) {
            // SAFETY: valid render context, consumed here; the caller vouches for OpenGL.
            unsafe { mpv_render_context_free(self.0.as_ptr()) };
        }
    }
}
