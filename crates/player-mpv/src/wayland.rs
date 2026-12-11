//! Video output on Wayland: a surface of our own below the window's surface, which mpv draws
//! into through its render API.
//!
//! mpv has no `wid` on Wayland; left alone it opens a window of its own. So the picture goes to
//! a `wl_subsurface` of the window's surface, placed below it, drawn with our own EGL context
//! (docs/decisions/0006). The window has to be transparent wherever the picture is to show.
//!
//! Two halves, as on macOS: [`WaylandVideo`] is the UI's, for keeping the picture the size of
//! the window; [`Output`] is what the player keeps to stop the drawing before mpv goes away.
//!
//! The UI's half also asks the compositor to keep the display on while something is watched
//! (docs/decisions/0030): on Wayland that is asked for a surface, and here is where the
//! window's is at hand.

use crate::ffi::{Core, render::RenderContext};
use khronos_egl as egl;
use std::{
    ffi::{CStr, c_char, c_void},
    ptr::{self, NonNull},
    sync::{
        Arc,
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
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};

const EGL_PLATFORM_WAYLAND_KHR: egl::Enum = 0x31D8;

type Egl = egl::DynamicInstance<egl::EGL1_5>;

/// Our Wayland objects have no events this code acts on.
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
delegate_noop!(NoState: ZwpIdleInhibitManagerV1);
delegate_noop!(NoState: ZwpIdleInhibitorV1);
delegate_noop!(NoState: ignore WlSurface);

/// What the UI thread and the render thread share.
struct Shared {
    /// The size the picture should have, in buffer pixels. Set by the UI thread.
    width: AtomicI32,
    height: AtomicI32,
    frames: AtomicU64,
    stop: AtomicBool,
}

/// The picture's surface. The UI keeps it and tells it the window's size.
pub struct WaylandVideo {
    connection: Connection,
    // Kept so our objects stay attached to a queue.
    // ponytail: never dispatched after setup, because nothing here acts on an event. Dispatch
    // it when the surface has to follow outputs (fractional or per-output scale).
    queue: EventQueue<NoState>,
    surface: WlSurface,
    subsurface: WlSubsurface,
    /// The window's own surface.
    window: WlSurface,
    /// The compositor's way to be asked to keep the display on, if it has one.
    inhibit: Option<ZwpIdleInhibitManagerV1>,
    /// The asking, while it is asked.
    inhibitor: Option<ZwpIdleInhibitorV1>,
    shared: Arc<Shared>,
    wake: mpsc::SyncSender<()>,
}

impl WaylandVideo {
    /// Makes the picture `width` by `height` buffer pixels, at an integer `scale`. Call when
    /// the window changes size or scale; cheap when nothing changed.
    pub fn set_size(&self, width: i32, height: i32, scale: i32) {
        let (width, height) = (width.max(1), height.max(1));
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
        self.surface.set_buffer_scale(scale.max(1));
        // A failed flush means the connection is gone, and the window with it.
        let _ = self.connection.flush();
        // Drawn again at the new size, also while paused.
        let _ = self.wake.try_send(());
    }

    /// Frames drawn so far, for checking that the picture is alive.
    pub fn frames_drawn(&self) -> u64 {
        self.shared.frames.load(Relaxed)
    }

    /// Asks the compositor to keep the display on for as long as the window shows, or stops
    /// asking. Says whether it is being asked: a compositor need not have a way.
    pub fn keep_awake(&mut self, on: bool) -> bool {
        match (on, self.inhibitor.take(), &self.inhibit) {
            (true, None, Some(manager)) => {
                let handle = self.queue.handle();
                self.inhibitor = Some(manager.create_inhibitor(&self.window, &handle, ()));
                let _ = self.connection.flush();
            }
            (false, Some(inhibitor), _) => {
                inhibitor.destroy();
                let _ = self.connection.flush();
            }
            (_, kept, _) => self.inhibitor = kept,
        }
        self.inhibitor.is_some()
    }
}

impl Drop for WaylandVideo {
    /// The window outlives what played in it, and its connection all of this: nothing here
    /// goes away by itself. The player has stopped drawing by now (`Output`).
    fn drop(&mut self) {
        self.keep_awake(false);
        self.subsurface.destroy();
        self.surface.destroy();
        let _ = self.connection.flush();
    }
}

/// What the player keeps of the video output: enough to stop the drawing.
pub(crate) struct Output {
    shared: Arc<Shared>,
    wake: mpsc::SyncSender<()>,
    render_thread: Option<JoinHandle<()>>,
}

impl Output {
    /// Stops the drawing and frees the render context. Has to happen before the mpv core is
    /// destroyed. The surface stays and shows its last frame.
    pub(crate) fn shut_down(&mut self) {
        self.shared.stop.store(true, Relaxed);
        let _ = self.wake.try_send(());
        if let Some(thread) = self.render_thread.take() {
            // The thread only ends by returning; if it panicked there is nothing left to free.
            let _ = thread.join();
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.shut_down();
    }
}

struct SendPointer(NonNull<c_void>);
// SAFETY: a `wl_display` may be used from any thread; libwayland serializes access itself.
unsafe impl Send for SendPointer {}

unsafe extern "C" fn wake_render_thread(context: *mut c_void) {
    // Called on mpv's threads and not allowed to call back into mpv: only wake the thread.
    // SAFETY: `context` is the sender the render thread keeps alive while this callback is set.
    let wake = unsafe { &*context.cast::<mpsc::SyncSender<()>>() };
    let _ = wake.try_send(());
}

unsafe extern "C" fn get_proc_address(context: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `context` is the EGL library the render thread keeps alive for as long as the
    // render context exists, and `name` is a NUL-terminated string from mpv.
    let (egl, name) = unsafe { (&*context.cast::<Egl>(), CStr::from_ptr(name)) };
    egl.get_proc_address(&name.to_string_lossy())
        .map_or(ptr::null_mut(), |function| function as *mut c_void)
}

/// Creates the surface below `parent` and points mpv's drawing at it. `size` is the window's
/// size in buffer pixels and its integer scale.
///
/// # Safety
/// `display` and `parent` must be the window's live `wl_display` and `wl_surface`, and stay so
/// for as long as the returned values exist.
pub(crate) unsafe fn create(
    core: &Arc<Core>,
    display: NonNull<c_void>,
    parent: NonNull<c_void>,
    (width, height, scale): (i32, i32, i32),
) -> Result<(WaylandVideo, Output), String> {
    // A second connection object over the window's `wl_display`, with an event queue of its own,
    // so nothing here touches the window's own dispatching.
    // SAFETY: the caller vouches for `display`.
    let backend = unsafe { Backend::from_foreign_display(display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    let (globals, queue) = registry_queue_init::<NoState>(&connection)
        .map_err(|error| format!("wayland registry: {error}"))?;
    let handle = queue.handle();
    let compositor: WlCompositor = globals
        .bind(&handle, 1..=4, ())
        .map_err(|error| format!("wl_compositor: {error}"))?;
    let subcompositor: WlSubcompositor = globals
        .bind(&handle, 1..=1, ())
        .map_err(|error| format!("wl_subcompositor: {error}"))?;
    let inhibit = globals.bind(&handle, 1..=1, ()).ok();

    // SAFETY: the caller vouches that `parent` is a live `wl_surface` on this display.
    let parent = unsafe { ObjectId::from_ptr(WlSurface::interface(), parent.as_ptr().cast()) }
        .and_then(|id| WlSurface::from_id(&connection, id))
        .map_err(|error| format!("the window's wl_surface: {error}"))?;

    let surface = compositor.create_surface(&handle, ());
    // An empty input region: the pointer over the picture belongs to the window.
    let no_input = compositor.create_region(&handle, ());
    surface.set_input_region(Some(&no_input));
    no_input.destroy();

    let subsurface = subcompositor.get_subsurface(&surface, &parent, &handle, ());
    subsurface.set_position(0, 0);
    subsurface.place_below(&parent);
    // Frames must not wait for the window to commit its own surface.
    subsurface.set_desync();
    surface.set_buffer_scale(scale.max(1));
    connection
        .flush()
        .map_err(|error| format!("wayland: {error}"))?;

    let shared = Arc::new(Shared {
        width: AtomicI32::new(width.max(1)),
        height: AtomicI32::new(height.max(1)),
        frames: AtomicU64::new(0),
        stop: AtomicBool::new(false),
    });
    let (wake, wakeups) = mpsc::sync_channel::<()>(1);
    let (ready, is_ready) = mpsc::channel();
    let render_thread = std::thread::Builder::new()
        .name("mpv render".to_owned())
        .spawn({
            let (core, display, surface) = (core.clone(), SendPointer(display), surface.id());
            let (shared, wake) = (shared.clone(), wake.clone());
            move || render_thread(&core, &display, surface, &shared, wake, &wakeups, &ready)
        })
        .map_err(|error| format!("render thread: {error}"))?;
    // mpv cannot start its video output without the render context, so nothing is loaded
    // before the thread has it.
    match is_ready.recv() {
        Ok(Ok(())) => {}
        Ok(Err(problem)) => return Err(problem),
        Err(_) => return Err("the render thread ended while setting up".to_owned()),
    }

    let video = WaylandVideo {
        connection,
        queue,
        surface,
        subsurface,
        window: parent,
        inhibit,
        inhibitor: None,
        shared: shared.clone(),
        wake: wake.clone(),
    };
    Ok((
        video,
        Output {
            shared,
            wake,
            render_thread: Some(render_thread),
        },
    ))
}

/// Everything EGL the render thread owns.
struct Drawing {
    egl: Egl,
    display: egl::Display,
    surface: egl::Surface,
    context: egl::Context,
    window: wayland_egl::WlEglSurface,
}

fn start_drawing(
    display: &SendPointer,
    surface: ObjectId,
    width: i32,
    height: i32,
) -> Result<Drawing, String> {
    // SAFETY: loads the system's libEGL; nothing else is required of the caller.
    let egl = unsafe { Egl::load_required() }.map_err(|error| format!("EGL: {error}"))?;
    // SAFETY: a live `wl_display`, as `create`'s caller vouched.
    let egl_display = unsafe {
        egl.get_platform_display(
            EGL_PLATFORM_WAYLAND_KHR,
            display.0.as_ptr(),
            &[egl::ATTRIB_NONE],
        )
    }
    .map_err(|error| format!("eglGetPlatformDisplay: {error}"))?;
    egl.initialize(egl_display)
        .map_err(|error| format!("eglInitialize: {error}"))?;
    egl.bind_api(egl::OPENGL_ES_API)
        .map_err(|error| format!("eglBindAPI: {error}"))?;
    #[rustfmt::skip]
    let attributes = [
        egl::SURFACE_TYPE, egl::WINDOW_BIT,
        egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
        egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8,
        egl::NONE,
    ];
    let config = egl
        .choose_first_config(egl_display, &attributes)
        .map_err(|error| format!("eglChooseConfig: {error}"))?
        .ok_or("no EGL configuration for an OpenGL ES 3 window")?;
    let context = egl
        .create_context(
            egl_display,
            config,
            None,
            &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE],
        )
        .map_err(|error| format!("eglCreateContext: {error}"))?;
    let window = wayland_egl::WlEglSurface::new(surface, width, height)
        .map_err(|error| format!("wl_egl_window: {error}"))?;
    // SAFETY: `window` is a live `wl_egl_window` for a surface on this display, and it is kept
    // for as long as the EGL surface.
    let egl_surface = unsafe {
        egl.create_platform_window_surface(
            egl_display,
            config,
            window.ptr().cast_mut(),
            &[egl::ATTRIB_NONE],
        )
    }
    .map_err(|error| format!("eglCreatePlatformWindowSurface: {error}"))?;
    egl.make_current(
        egl_display,
        Some(egl_surface),
        Some(egl_surface),
        Some(context),
    )
    .map_err(|error| format!("eglMakeCurrent: {error}"))?;
    // Never wait in eglSwapBuffers for the compositor's frame callbacks: mpv paces the frames,
    // and a hidden surface would stall the thread.
    egl.swap_interval(egl_display, 0)
        .map_err(|error| format!("eglSwapInterval: {error}"))?;
    Ok(Drawing {
        egl,
        display: egl_display,
        surface: egl_surface,
        context,
        window,
    })
}

/// Owns the EGL context and mpv's render context from start to finish.
fn render_thread(
    core: &Core,
    display: &SendPointer,
    surface: ObjectId,
    shared: &Shared,
    wake: mpsc::SyncSender<()>,
    wakeups: &mpsc::Receiver<()>,
    ready: &mpsc::Sender<Result<(), String>>,
) {
    let (mut width, mut height) = (shared.width.load(Relaxed), shared.height.load(Relaxed));
    let drawing = match start_drawing(display, surface, width, height) {
        Ok(drawing) => drawing,
        Err(problem) => {
            let _ = ready.send(Err(problem));
            return;
        }
    };
    // SAFETY: the EGL context is current on this thread; `get_proc_address` gets the EGL
    // library, which outlives the render context (it is dropped at the end of this function,
    // after the context is freed); the display is live, as `create`'s caller vouched.
    let render = unsafe {
        RenderContext::new_opengl(
            core,
            get_proc_address,
            (&raw const drawing.egl).cast_mut().cast(),
            Some(display.0),
        )
    };
    let render = match render {
        Ok(render) => render,
        Err(problem) => {
            let _ = ready.send(Err(problem));
            return;
        }
    };
    let wake = Box::into_raw(Box::new(wake));
    // SAFETY: `wake` stays allocated until the callback is unset below.
    unsafe { render.set_update_callback(Some(wake_render_thread), wake.cast()) };
    let _ = ready.send(Ok(()));

    while wakeups.recv().is_ok() {
        if shared.stop.load(Relaxed) {
            break;
        }
        let wanted = (shared.width.load(Relaxed), shared.height.load(Relaxed));
        if wanted != (width, height) {
            (width, height) = wanted;
            drawing.window.resize(width, height, 0, 0);
        }
        // SAFETY: the context is current, and framebuffer 0 is the window surface, which is
        // `width` by `height` after the resize above.
        unsafe { render.render(0, width, height) };
        // Commits the subsurface. It is desynchronized, so this shows without the window
        // committing.
        if let Err(error) = drawing.egl.swap_buffers(drawing.display, drawing.surface) {
            log::warn!("eglSwapBuffers: {error}");
        }
        render.report_swap();
        shared.frames.fetch_add(1, Relaxed);
    }

    // SAFETY: the callback is unset before what it points to is freed; `wake` came from
    // `Box::into_raw` above and is freed once; the context is still current for `free`.
    unsafe {
        render.set_update_callback(None, ptr::null_mut());
        drop(Box::from_raw(wake));
        render.free();
    }
    let Drawing {
        egl,
        display,
        surface,
        context,
        window,
    } = drawing;
    // Best effort from here: the thread is ending either way.
    let _ = egl.make_current(display, None, None, None);
    let _ = egl.destroy_surface(display, surface);
    let _ = egl.destroy_context(display, context);
    drop(window);
}
