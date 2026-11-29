//! Minimal hand-written libmpv FFI for the spike (client API 2.6, mpv 0.42).
//! Enum values and struct layouts were read from the installed `mpv/client.h`, `render.h`,
//! `render_gl.h`. The product should use a maintained binding instead of this.
#![allow(non_camel_case_types, dead_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};

#[repr(C)]
pub struct mpv_handle {
    _private: [u8; 0],
}
#[repr(C)]
pub struct mpv_render_context {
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
pub struct mpv_render_param {
    pub kind: c_int,
    pub data: *mut c_void,
}
#[repr(C)]
pub struct mpv_opengl_init_params {
    pub get_proc_address: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
    pub get_proc_address_ctx: *mut c_void,
}
#[repr(C)]
pub struct mpv_opengl_fbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_DOUBLE: c_int = 5;

const EVENT_NONE: c_int = 0;
const EVENT_SHUTDOWN: c_int = 1;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const EVENT_VIDEO_RECONFIG: c_int = 17;
const EVENT_PLAYBACK_RESTART: c_int = 21;
const EVENT_PROPERTY_CHANGE: c_int = 22;

pub const RENDER_PARAM_API_TYPE: c_int = 1;
pub const RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub const RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub const RENDER_PARAM_FLIP_Y: c_int = 4;
pub const RENDER_PARAM_WL_DISPLAY: c_int = 9;
pub const RENDER_API_TYPE_OPENGL: &CStr = c"opengl";

#[link(name = "mpv")]
unsafe extern "C" {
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
    fn mpv_free(data: *mut c_void);
    fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int;
    fn mpv_observe_property(
        ctx: *mut mpv_handle,
        userdata: u64,
        name: *const c_char,
        format: c_int,
    ) -> c_int;
    fn mpv_wait_event(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
    fn mpv_error_string(error: c_int) -> *const c_char;

    pub fn mpv_render_context_create(
        res: *mut *mut mpv_render_context,
        mpv: *mut mpv_handle,
        params: *mut mpv_render_param,
    ) -> c_int;
    pub fn mpv_render_context_set_update_callback(
        ctx: *mut mpv_render_context,
        callback: Option<unsafe extern "C" fn(*mut c_void)>,
        callback_ctx: *mut c_void,
    );
    pub fn mpv_render_context_render(
        ctx: *mut mpv_render_context,
        params: *mut mpv_render_param,
    ) -> c_int;
    pub fn mpv_render_context_report_swap(ctx: *mut mpv_render_context);
    pub fn mpv_render_context_free(ctx: *mut mpv_render_context);
}

#[derive(Debug)]
pub enum Event {
    None,
    Shutdown,
    FileLoaded,
    EndFile,
    VideoReconfig,
    PlaybackRestart,
    Flag(String, bool),
    Double(String, f64),
    Other,
}

/// The mpv client API is thread-safe, so the handle may be shared freely.
pub struct Mpv(pub *mut mpv_handle);
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

fn cstr(s: &str) -> CString {
    CString::new(s).expect("spike strings contain no NUL")
}

fn check(what: &str, code: c_int) {
    if code < 0 {
        let msg = unsafe { CStr::from_ptr(mpv_error_string(code)) }.to_string_lossy();
        eprintln!("mpv: {what} failed: {msg}");
    }
}

impl Mpv {
    /// Creates and initializes a core with `options` applied before init.
    pub fn new(options: &[(&str, &str)]) -> Self {
        let ctx = unsafe { mpv_create() };
        assert!(!ctx.is_null(), "mpv_create failed");
        for (name, value) in options {
            check(name, unsafe {
                mpv_set_option_string(ctx, cstr(name).as_ptr(), cstr(value).as_ptr())
            });
        }
        check("initialize", unsafe { mpv_initialize(ctx) });
        Self(ctx)
    }

    pub fn command(&self, args: &[&str]) {
        let owned: Vec<CString> = args.iter().map(|a| cstr(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        check(args[0], unsafe { mpv_command(self.0, ptrs.as_mut_ptr()) });
    }

    pub fn set(&self, name: &str, value: &str) {
        check(name, unsafe {
            mpv_set_property_string(self.0, cstr(name).as_ptr(), cstr(value).as_ptr())
        });
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let raw = unsafe { mpv_get_property_string(self.0, cstr(name).as_ptr()) };
        if raw.is_null() {
            return None;
        }
        let value = unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned();
        unsafe { mpv_free(raw.cast()) };
        Some(value)
    }

    pub fn observe(&self, name: &str, format: c_int) {
        check(name, unsafe {
            mpv_observe_property(self.0, 0, cstr(name).as_ptr(), format)
        });
    }

    /// Blocks up to `timeout` seconds. Call from one dedicated thread only.
    pub fn wait_event(&self, timeout: f64) -> Event {
        let ev = unsafe { &*mpv_wait_event(self.0, timeout) };
        match ev.event_id {
            EVENT_NONE => Event::None,
            EVENT_SHUTDOWN => Event::Shutdown,
            EVENT_FILE_LOADED => Event::FileLoaded,
            EVENT_END_FILE => Event::EndFile,
            EVENT_VIDEO_RECONFIG => Event::VideoReconfig,
            EVENT_PLAYBACK_RESTART => Event::PlaybackRestart,
            EVENT_PROPERTY_CHANGE => {
                let prop = unsafe { &*(ev.data as *const mpv_event_property) };
                let name = unsafe { CStr::from_ptr(prop.name) }
                    .to_string_lossy()
                    .into_owned();
                match prop.format {
                    FORMAT_FLAG => Event::Flag(name, unsafe { *(prop.data as *const c_int) } != 0),
                    FORMAT_DOUBLE => Event::Double(name, unsafe { *(prop.data as *const f64) }),
                    _ => Event::Other, // property currently unavailable
                }
            }
            _ => Event::Other,
        }
    }

    pub fn destroy(&self) {
        unsafe { mpv_terminate_destroy(self.0) };
    }
}
