//! Linux video surfaces for the spike.
//!
//! Wayland (PLAN.md D3): mpv has no `wid` there, so we create our own `wl_subsurface` of GPUI's
//! surface, place it *below* the parent, and draw into it with mpv's render API through our own
//! EGL context. GPUI's window is transparent, so the video shows through wherever GPUI paints
//! nothing, and GPUI controls are composited on top by the compositor.
//!
//! X11: mpv embeds with `wid` (a child X window). A child window always covers its parent's own
//! content, so GPUI cannot draw over the video; this path exists to show that and to try mpv's
//! OSD as the controls fallback (D4).

use crate::mpv::{
    Mpv, RENDER_API_TYPE_OPENGL, RENDER_PARAM_API_TYPE, RENDER_PARAM_FLIP_Y,
    RENDER_PARAM_OPENGL_FBO, RENDER_PARAM_OPENGL_INIT_PARAMS, RENDER_PARAM_WL_DISPLAY,
    mpv_opengl_fbo, mpv_opengl_init_params, mpv_render_context, mpv_render_context_create,
    mpv_render_context_free, mpv_render_context_render, mpv_render_context_report_swap,
    mpv_render_context_set_update_callback, mpv_render_param,
};
use gpui::{AnyElement, App, Window, div, prelude::*};
use khronos_egl as egl;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    thread::JoinHandle,
};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry,
        wl_subcompositor::WlSubcompositor, wl_subsurface::WlSubsurface, wl_surface::WlSurface,
    },
};

const EGL_PLATFORM_WAYLAND_KHR: egl::Enum = 0x31D8;

/// Our Wayland objects have no events we care about.
struct NoState;
impl Dispatch<WlRegistry, GlobalListContents> for NoState {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(NoState: WlCompositor);
delegate_noop!(NoState: WlSubcompositor);
delegate_noop!(NoState: WlSubsurface);
delegate_noop!(NoState: WlRegion);
delegate_noop!(NoState: ignore WlSurface);

/// State shared between the UI thread and the render thread.
struct Shared {
    /// Target size of the video surface in buffer pixels, set by the UI thread.
    width: AtomicI32,
    height: AtomicI32,
    frames: AtomicU64,
    stop: AtomicBool,
}

pub struct WaylandHost {
    connection: Connection,
    // Kept alive so our objects stay attached to a queue. Never dispatched after setup: the
    // objects have no events we use. A product would dispatch it.
    _queue: EventQueue<NoState>,
    video: WlSurface,
    _subsurface: WlSubsurface,
    shared: Arc<Shared>,
    wake: mpsc::SyncSender<()>,
    render_thread: Mutex<Option<JoinHandle<()>>>,
}

pub enum Host {
    Wayland(Box<WaylandHost>),
    X11,
}

struct SendPtr(*mut c_void);
// SAFETY: wl_display and mpv handles are documented as thread-safe.
unsafe impl Send for SendPtr {}

unsafe extern "C" fn on_mpv_update(ctx: *mut c_void) {
    // Arbitrary mpv thread; must not call into mpv. Just wake the render thread.
    let wake = unsafe { &*ctx.cast::<mpsc::SyncSender<()>>() };
    let _ = wake.try_send(());
}

unsafe extern "C" fn get_proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let lib = unsafe { &*ctx.cast::<egl::DynamicInstance<egl::EGL1_5>>() };
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    lib.get_proc_address(&name)
        .map_or(ptr::null_mut(), |function| function as *mut c_void)
}

/// Owns the EGL context and the mpv render context for the lifetime of the thread.
fn render_thread(
    display: SendPtr,
    mpv: SendPtr,
    video: ObjectId,
    shared: Arc<Shared>,
    wake: mpsc::SyncSender<()>,
    wakeups: mpsc::Receiver<()>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let (mut width, mut height) = (shared.width.load(Relaxed), shared.height.load(Relaxed));
    let setup = || -> Result<_, String> {
        let lib = unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required() }
            .map_err(|e| e.to_string())?;
        let egl_display = unsafe {
            lib.get_platform_display(EGL_PLATFORM_WAYLAND_KHR, display.0, &[egl::ATTRIB_NONE])
        }
        .map_err(|e| format!("eglGetPlatformDisplay: {e}"))?;
        lib.initialize(egl_display)
            .map_err(|e| format!("eglInitialize: {e}"))?;
        lib.bind_api(egl::OPENGL_ES_API)
            .map_err(|e| format!("eglBindAPI: {e}"))?;
        #[rustfmt::skip]
        let attributes = [
            egl::SURFACE_TYPE, egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
            egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8,
            egl::NONE,
        ];
        let config = lib
            .choose_first_config(egl_display, &attributes)
            .map_err(|e| format!("eglChooseConfig: {e}"))?
            .ok_or("no matching EGL config")?;
        let context = lib
            .create_context(
                egl_display,
                config,
                None,
                &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE],
            )
            .map_err(|e| format!("eglCreateContext: {e}"))?;
        let window =
            wayland_egl::WlEglSurface::new(video, width, height).map_err(|e| e.to_string())?;
        let surface = unsafe {
            lib.create_platform_window_surface(
                egl_display,
                config,
                window.ptr() as *mut c_void,
                &[egl::ATTRIB_NONE],
            )
        }
        .map_err(|e| format!("eglCreatePlatformWindowSurface: {e}"))?;
        lib.make_current(egl_display, Some(surface), Some(surface), Some(context))
            .map_err(|e| format!("eglMakeCurrent: {e}"))?;
        // Never block in eglSwapBuffers on the compositor's frame callbacks: mpv paces the frames,
        // and a hidden surface would otherwise stall the thread.
        lib.swap_interval(egl_display, 0)
            .map_err(|e| format!("eglSwapInterval: {e}"))?;
        Ok((lib, egl_display, surface, window))
    };
    let (lib, egl_display, surface, window) = match setup() {
        Ok(parts) => parts,
        Err(error) => {
            ready.send(Err(error)).ok();
            return;
        }
    };

    let mut render: *mut mpv_render_context = ptr::null_mut();
    let mut init = mpv_opengl_init_params {
        get_proc_address: Some(get_proc_address),
        get_proc_address_ctx: (&raw const lib).cast_mut().cast(),
    };
    let mut params = [
        mpv_render_param {
            kind: RENDER_PARAM_API_TYPE,
            data: RENDER_API_TYPE_OPENGL.as_ptr().cast_mut().cast(),
        },
        mpv_render_param {
            kind: RENDER_PARAM_OPENGL_INIT_PARAMS,
            data: (&raw mut init).cast(),
        },
        // Lets mpv's VAAPI interop find the display for zero-copy hardware decoding.
        mpv_render_param {
            kind: RENDER_PARAM_WL_DISPLAY,
            data: display.0,
        },
        mpv_render_param {
            kind: 0,
            data: ptr::null_mut(),
        },
    ];
    let code = unsafe { mpv_render_context_create(&mut render, mpv.0.cast(), params.as_mut_ptr()) };
    if code < 0 {
        ready
            .send(Err(format!("mpv_render_context_create: {code}")))
            .ok();
        return;
    }
    // Leaked on purpose: lives as long as the render context can call back.
    let wake = Box::into_raw(Box::new(wake));
    unsafe { mpv_render_context_set_update_callback(render, Some(on_mpv_update), wake.cast()) };
    ready.send(Ok(())).ok();

    while wakeups.recv().is_ok() {
        if shared.stop.load(Relaxed) {
            break;
        }
        let target = (shared.width.load(Relaxed), shared.height.load(Relaxed));
        if target != (width, height) {
            (width, height) = target;
            window.resize(width, height, 0, 0);
        }
        let mut fbo = mpv_opengl_fbo {
            fbo: 0,
            w: width,
            h: height,
            internal_format: 0,
        };
        let mut flip_y: c_int = 1;
        let mut params = [
            mpv_render_param {
                kind: RENDER_PARAM_OPENGL_FBO,
                data: (&raw mut fbo).cast(),
            },
            mpv_render_param {
                kind: RENDER_PARAM_FLIP_Y,
                data: (&raw mut flip_y).cast(),
            },
            mpv_render_param {
                kind: 0,
                data: ptr::null_mut(),
            },
        ];
        unsafe { mpv_render_context_render(render, params.as_mut_ptr()) };
        // Commits the subsurface. It is desynchronized, so this shows without a parent commit.
        if let Err(error) = lib.swap_buffers(egl_display, surface) {
            eprintln!("eglSwapBuffers: {error}");
        }
        unsafe { mpv_render_context_report_swap(render) };
        shared.frames.fetch_add(1, Relaxed);
    }

    unsafe {
        mpv_render_context_set_update_callback(render, None, ptr::null_mut());
        mpv_render_context_free(render);
    }
    lib.make_current(egl_display, None, None, None).ok();
}

impl Host {
    /// GPUI must leave the video region unpainted on Wayland; on X11 the child window covers it anyway.
    pub const TRANSPARENT_WINDOW: bool = true;

    pub fn new(mpv: &Arc<Mpv>, window: &mut Window, _cx: &mut App) -> Self {
        // Fully qualified: `gpui::Window` has its own, unrelated `window_handle` method.
        let raw_window = HasWindowHandle::window_handle(window)
            .expect("window handle")
            .as_raw();
        let raw_display = HasDisplayHandle::display_handle(window)
            .expect("display handle")
            .as_raw();
        match (raw_window, raw_display) {
            (RawWindowHandle::Wayland(surface), RawDisplayHandle::Wayland(display)) => {
                mpv.set("vo", "libmpv");
                Self::Wayland(Box::new(WaylandHost::new(
                    mpv,
                    display.display.as_ptr(),
                    surface.surface.as_ptr(),
                    window,
                )))
            }
            (RawWindowHandle::Xcb(xcb), _) => {
                // mpv creates a child X window inside ours and renders into it with its own VO.
                mpv.set("wid", &xcb.window.get().to_string());
                mpv.set("vo", "gpu-next");
                Self::X11
            }
            other => panic!("unsupported window system: {other:?}"),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Wayland(_) => "wayland: render API (EGL/GLES) on a wl_subsurface below GPUI",
            Self::X11 => "x11: mpv wid child window (vo=gpu-next)",
        }
    }

    /// The video region in the element tree: nothing is painted, the surface below shows through.
    pub fn element(&self) -> AnyElement {
        div().size_full().into_any_element()
    }

    /// Keeps the video surface the size of the window. Called on every render of the player view.
    pub fn sync(&self, window: &Window) {
        if let Self::Wayland(host) = self {
            host.sync(window);
        }
    }

    pub fn frames(&self) -> u64 {
        match self {
            Self::Wayland(host) => host.shared.frames.load(Relaxed),
            Self::X11 => 0, // mpv presents by itself
        }
    }

    pub fn size(&self) -> (i32, i32) {
        match self {
            Self::Wayland(host) => (
                host.shared.width.load(Relaxed),
                host.shared.height.load(Relaxed),
            ),
            Self::X11 => (0, 0),
        }
    }

    /// Frees the render context. Must happen before the mpv core is destroyed.
    pub fn shutdown(&self) {
        if let Self::Wayland(host) = self {
            host.shared.stop.store(true, Relaxed);
            host.wake.try_send(()).ok();
            if let Some(thread) = host
                .render_thread
                .lock()
                .expect("render thread lock")
                .take()
            {
                thread.join().ok();
            }
        }
    }
}

fn buffer_size(window: &Window) -> (i32, i32, i32) {
    // Integer scale only; fractional scaling would need wp_viewporter on the subsurface.
    let scale = window.scale_factor().ceil().max(1.) as i32;
    let size = window.viewport_size();
    (
        (f32::from(size.width) as i32 * scale).max(1),
        (f32::from(size.height) as i32 * scale).max(1),
        scale,
    )
}

impl WaylandHost {
    fn new(
        mpv: &Arc<Mpv>,
        display: *mut c_void,
        parent_surface: *mut c_void,
        window: &Window,
    ) -> Self {
        // A second wayland-rs connection object over GPUI's wl_display, with its own event queue,
        // so nothing here touches GPUI's dispatching.
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) =
            registry_queue_init::<NoState>(&connection).expect("wayland registry");
        let handle = queue.handle();
        let compositor: WlCompositor = globals.bind(&handle, 1..=4, ()).expect("wl_compositor");
        let subcompositor: WlSubcompositor =
            globals.bind(&handle, 1..=1, ()).expect("wl_subcompositor");

        // SAFETY: GPUI hands out a live wl_surface proxy on this same wl_display.
        let parent_id =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), parent_surface.cast()) }
                .expect("GPUI's wl_surface");
        let parent = WlSurface::from_id(&connection, parent_id).expect("GPUI's wl_surface proxy");

        let video = compositor.create_surface(&handle, ());
        // Empty input region: pointer input over the video goes to GPUI's surface.
        let no_input = compositor.create_region(&handle, ());
        video.set_input_region(Some(&no_input));
        no_input.destroy();

        let subsurface = subcompositor.get_subsurface(&video, &parent, &handle, ());
        subsurface.set_position(0, 0);
        subsurface.place_below(&parent);
        // Video frames must not wait for GPUI to commit its own surface.
        subsurface.set_desync();

        let (width, height, scale) = buffer_size(window);
        video.set_buffer_scale(scale);
        connection.flush().expect("wayland flush");

        let shared = Arc::new(Shared {
            width: AtomicI32::new(width),
            height: AtomicI32::new(height),
            frames: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        let (wake, wakeups) = mpsc::sync_channel::<()>(1);
        let (ready_tx, ready) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("mpv-render".into())
            .spawn({
                let (display, mpv) = (SendPtr(display), SendPtr(mpv.0.cast()));
                let (video, shared, wake) = (video.id(), shared.clone(), wake.clone());
                move || render_thread(display, mpv, video, shared, wake, wakeups, ready_tx)
            })
            .expect("spawning the render thread");
        // vo=libmpv fails to start without a render context, so wait for it before any loadfile.
        match ready.recv() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => panic!("video surface setup failed: {error}"),
            Err(_) => panic!("render thread died during setup"),
        }

        Self {
            connection,
            _queue: queue,
            video,
            _subsurface: subsurface,
            shared,
            wake,
            render_thread: Mutex::new(Some(thread)),
        }
    }

    fn sync(&self, window: &Window) {
        let (width, height, scale) = buffer_size(window);
        if (width, height)
            == (
                self.shared.width.load(Relaxed),
                self.shared.height.load(Relaxed),
            )
        {
            return;
        }
        self.shared.width.store(width, Relaxed);
        self.shared.height.store(height, Relaxed);
        self.video.set_buffer_scale(scale);
        self.connection.flush().ok();
        self.wake.try_send(()).ok(); // redraw at the new size even while paused
    }
}
