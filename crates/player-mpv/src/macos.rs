//! Video output on macOS: an `NSView` whose layer mpv draws into through its render API.
//!
//! mpv ignores `--wid` on macOS (it always opens a window of its own), so the render API with an
//! OpenGL context owned by the host is the only way to embed it (docs/decisions/0002). The
//! structure follows mpv's own host for this, `video/out/mac/gl_layer.swift`.
//!
//! Two halves: [`VideoView`] is the view, belongs to the UI and stays on the main thread;
//! [`Output`] is what the player keeps to shut the drawing down before mpv goes away.

// OpenGL is deprecated on macOS. It is still the only backend the render API has there.
#![allow(deprecated)]

use crate::ffi::{Core, render::RenderContext};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, class, define_class, msg_send,
    rc::{Allocated, Retained, autoreleasepool},
    runtime::{AnyObject, NSObject},
};
use objc2_core_foundation::CFTimeInterval;
use objc2_core_video::CVTimeStamp;
use objc2_open_gl::{
    CGLChoosePixelFormat, CGLContextObj, CGLContextParameter, CGLCreateContext, CGLFlushDrawable,
    CGLLockContext, CGLOpenGLProfile, CGLPixelFormatAttribute, CGLPixelFormatObj,
    CGLReleaseContext, CGLReleasePixelFormat, CGLRetainContext, CGLRetainPixelFormat,
    CGLSetCurrentContext, CGLSetParameter, CGLUnlockContext,
};
use objc2_quartz_core::{CALayer, CAOpenGLLayer};
use std::{
    ffi::{c_char, c_void},
    ptr::{self, NonNull},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicI32, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
};

#[link(name = "OpenGL", kind = "framework")]
unsafe extern "C" {
    fn glGetIntegerv(name: u32, values: *mut i32);
    fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    fn glClear(mask: u32);
}
const GL_VIEWPORT: u32 = 0x0BA2;
const GL_DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
/// `RTLD_DEFAULT` on Darwin.
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

unsafe extern "C" fn get_proc_address(_: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: OpenGL.framework is linked into the process, so its functions resolve by name
    // among the global symbols; `name` is a NUL-terminated string from mpv.
    unsafe { dlsym(RTLD_DEFAULT, name) }
}

/// The OpenGL context mpv draws with, and its pixel format. Released when the last user (the
/// layer, CoreAnimation's copies of it, the player) lets go.
struct Gl {
    context: CGLContextObj,
    pixel_format: CGLPixelFormatObj,
}

// SAFETY: CGL objects may be used from any thread; use of the context is serialized with
// `CGLLockContext` wherever it is made current.
unsafe impl Send for Gl {}
// SAFETY: as above.
unsafe impl Sync for Gl {}

impl Drop for Gl {
    fn drop(&mut self) {
        // SAFETY: both were created by us and this is our reference to each.
        unsafe {
            CGLReleaseContext(self.context);
            CGLReleasePixelFormat(self.pixel_format);
        }
    }
}

struct State {
    gl: Gl,
    /// `None` once the output is shut down; the layer then draws black.
    render: Mutex<Option<RenderContext>>,
    /// CoreAnimation sometimes reports framebuffer 0 for a layer that has one; mpv's own host
    /// keeps the last one that was not 0, and so does this.
    framebuffer: AtomicI32,
    frames: AtomicU64,
}

define_class!(
    // SAFETY: `CAOpenGLLayer` is made to be subclassed through exactly these methods, and
    // `VideoLayer` has no `Drop` impl of its own.
    #[unsafe(super(CAOpenGLLayer, CALayer, NSObject))]
    #[thread_kind = AllocAnyThread]
    #[name = "BlitfinVideoLayer"]
    #[ivars = Arc<State>]
    struct VideoLayer;

    impl VideoLayer {
        #[unsafe(method(canDrawInCGLContext:pixelFormat:forLayerTime:displayTime:))]
        fn can_draw(&self, _: CGLContextObj, _: CGLPixelFormatObj, _: CFTimeInterval, _: *const CVTimeStamp) -> bool {
            true
        }

        #[unsafe(method(drawInCGLContext:pixelFormat:forLayerTime:displayTime:))]
        fn draw(&self, context: CGLContextObj, _: CGLPixelFormatObj, _: CFTimeInterval, _: *const CVTimeStamp) {
            self.render(context);
        }

        // The two "copy" methods return an object the caller owns; CoreAnimation releases it.
        #[unsafe(method(copyCGLPixelFormatForDisplayMask:))]
        fn copy_pixel_format(&self, _: u32) -> CGLPixelFormatObj {
            // SAFETY: a live pixel format, kept alive by the ivars.
            unsafe { CGLRetainPixelFormat(self.ivars().gl.pixel_format) }
        }

        #[unsafe(method(copyCGLContextForPixelFormat:))]
        fn copy_context(&self, _: CGLPixelFormatObj) -> CGLContextObj {
            // SAFETY: a live context, kept alive by the ivars.
            unsafe { CGLRetainContext(self.ivars().gl.context) }
        }

        // CoreAnimation makes presentation copies of layers with this initializer. Without it a
        // copy would have no ivars.
        #[unsafe(method_id(initWithLayer:))]
        fn init_with_layer(this: Allocated<Self>, layer: &AnyObject) -> Retained<Self> {
            // SAFETY: `isKindOfClass:` takes a class and returns a BOOL.
            let is_ours: bool = unsafe { msg_send![layer, isKindOfClass: Self::class()] };
            // CoreAnimation only copies a layer into its own class. Anything else is a broken
            // invariant with no way to report it from here.
            assert!(is_ours, "initWithLayer: with a layer of another class");
            // SAFETY: just checked that `layer` is a `VideoLayer`.
            let other = unsafe { &*ptr::from_ref(layer).cast::<VideoLayer>() };
            let this = this.set_ivars(other.ivars().clone());
            // SAFETY: the designated initializer of the superclass for this case.
            unsafe { msg_send![super(this), initWithLayer: layer] }
        }
    }
);

impl VideoLayer {
    /// Runs with `context` current (CoreAnimation sees to that), on the render thread or, while
    /// the window is being resized, on the main thread.
    fn render(&self, context: CGLContextObj) {
        let state = self.ivars();
        // Held for the whole draw, so the render context cannot be freed under it.
        let render = state.render.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: `context` is current on this thread and locked for the duration, the queries
        // write to variables of the right size, and the framebuffer and size given to mpv are
        // the ones CoreAnimation set up for this draw.
        unsafe {
            CGLLockContext(context);
            let mut bound = 0;
            glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &raw mut bound);
            if bound != 0 {
                state.framebuffer.store(bound, Relaxed);
            }
            let mut viewport = [0i32; 4];
            glGetIntegerv(GL_VIEWPORT, viewport.as_mut_ptr());
            match &*render {
                Some(render) => {
                    render.render(state.framebuffer.load(Relaxed), viewport[2], viewport[3])
                }
                None => {
                    glClearColor(0., 0., 0., 1.);
                    glClear(GL_COLOR_BUFFER_BIT);
                }
            }
            CGLFlushDrawable(context);
            CGLUnlockContext(context);
        }
        if let Some(render) = &*render {
            render.report_swap();
        }
        state.frames.fetch_add(1, Relaxed);
    }
}

struct SendLayer(Retained<VideoLayer>);
// SAFETY: a `CALayer` may be displayed from a background thread inside a `CATransaction`, which
// is what mpv's own host and IINA do; OpenGL use is serialized with `CGLLockContext`.
unsafe impl Send for SendLayer {}

unsafe extern "C" fn wake_render_thread(context: *mut c_void) {
    // Called on mpv's threads and not allowed to call back into mpv: only wake the thread.
    // SAFETY: `context` is the sender `Output` keeps alive for as long as this callback is set.
    let wake = unsafe { &*context.cast::<mpsc::SyncSender<()>>() };
    let _ = wake.try_send(());
}

/// The view the picture appears in. The UI embeds it in its window and keeps it; it must stay
/// on the main thread.
pub struct VideoView {
    view: Retained<AnyObject>,
    layer: Retained<VideoLayer>,
    state: Arc<State>,
}

impl VideoView {
    /// The `NSView`, for embedding in a window.
    pub fn ns_view(&self) -> NonNull<c_void> {
        NonNull::from(&*self.view).cast()
    }

    /// Tells the view how many device pixels the window has per point. Call when the window
    /// moves to a screen with another density; cheap when nothing changed.
    pub fn set_backing_scale(&self, scale: f64) {
        if self.layer.contentsScale() != scale {
            self.layer.setContentsScale(scale);
        }
    }

    /// Frames drawn so far, for checking that the picture is alive.
    pub fn frames_drawn(&self) -> u64 {
        self.state.frames.load(Relaxed)
    }
}

/// What the player keeps of the video output: enough to stop the drawing.
pub(crate) struct Output {
    state: Arc<State>,
    /// What mpv's update callback points to. Freed in `shut_down`, after the callback is unset.
    wake: *mut mpsc::SyncSender<()>,
}

// SAFETY: `wake` is only read by mpv's callback (a `SyncSender` may be used from any thread) and
// freed once, in `shut_down`, which takes `&mut self`.
unsafe impl Send for Output {}

fn cgl(what: &str, error: objc2_open_gl::CGLError) -> Result<(), String> {
    if error.0 == 0 {
        Ok(())
    } else {
        Err(format!("{what}: CGL error {}", error.0))
    }
}

/// Creates the view and points mpv's drawing at it. Main thread only.
pub(crate) fn create(core: &Core) -> Result<(VideoView, Output), String> {
    let attributes = [
        CGLPixelFormatAttribute::CGLPFAOpenGLProfile,
        CGLPixelFormatAttribute(CGLOpenGLProfile::CGLOGLPVersion_3_2_Core.0),
        CGLPixelFormatAttribute::CGLPFAAccelerated,
        CGLPixelFormatAttribute::CGLPFADoubleBuffer,
        CGLPixelFormatAttribute::CGLPFAAllowOfflineRenderers,
        CGLPixelFormatAttribute::CGLPFASupportsAutomaticGraphicsSwitching,
        CGLPixelFormatAttribute(0),
    ];
    let mut pixel_format: CGLPixelFormatObj = ptr::null_mut();
    let mut context: CGLContextObj = ptr::null_mut();
    let mut formats = 0;
    // SAFETY: the attribute list is terminated with 0 and the out-pointers are valid.
    cgl("choosing a pixel format", unsafe {
        CGLChoosePixelFormat(
            NonNull::from(&attributes[0]),
            NonNull::from(&mut pixel_format),
            NonNull::from(&mut formats),
        )
    })?;
    // SAFETY: `pixel_format` was just created; no context is shared with; valid out-pointer.
    let created = cgl("creating an OpenGL context", unsafe {
        CGLCreateContext(pixel_format, ptr::null_mut(), NonNull::from(&mut context))
    });
    if let Err(error) = created {
        // SAFETY: ours, and not used again.
        unsafe { CGLReleasePixelFormat(pixel_format) };
        return Err(error);
    }
    // From here on `gl` releases both when dropped.
    let gl = Gl {
        context,
        pixel_format,
    };

    // The render context, and the VideoToolbox interop inside it, bind to the current context.
    // SAFETY: a live context; made current only for the two calls, on this thread.
    let render = unsafe {
        let mut swap_interval = 1;
        CGLSetParameter(
            gl.context,
            CGLContextParameter::CGLCPSwapInterval,
            NonNull::from(&mut swap_interval),
        );
        CGLSetCurrentContext(gl.context);
        let render = RenderContext::new_opengl(core, get_proc_address, ptr::null_mut(), None);
        CGLSetCurrentContext(ptr::null_mut());
        render
    }?;

    let state = Arc::new(State {
        gl,
        render: Mutex::new(Some(render)),
        framebuffer: AtomicI32::new(1),
        frames: AtomicU64::new(0),
    });
    let layer = VideoLayer::alloc().set_ivars(state.clone());
    // SAFETY: `init` is the designated initializer of `CAOpenGLLayer`.
    let layer: Retained<VideoLayer> = unsafe { msg_send![super(layer), init] };
    // Drawn when mpv has a frame, not on a timer.
    layer.setAsynchronous(false);
    layer.setNeedsDisplayOnBoundsChange(true);
    layer.setOpaque(true);

    // A layer-hosting view: the layer is set first, then `wantsLayer`.
    // SAFETY: plain AppKit calls with the argument types they declare, on the main thread.
    let view: Retained<AnyObject> = unsafe {
        let view: Allocated<AnyObject> = msg_send![class!(NSView), alloc];
        let view: Retained<AnyObject> = msg_send![view, init];
        let _: () = msg_send![&*view, setLayer: &*layer];
        let _: () = msg_send![&*view, setWantsLayer: true];
        view
    };

    // mpv says when a frame is ready; this thread then has the layer drawn. Drawing blocks until
    // the frame is due, which is why it has a thread of its own.
    let (wake, wakeups) = mpsc::sync_channel::<()>(1);
    let render_layer = SendLayer(layer.clone());
    std::thread::Builder::new()
        .name("mpv render".to_owned())
        .spawn(move || {
            let render_layer = render_layer;
            // Ends when `Output::shut_down` drops the sender.
            while wakeups.recv().is_ok() {
                // SAFETY: `CATransaction` class methods without arguments; `display` on a layer
                // from a background thread is allowed inside a transaction.
                autoreleasepool(|_| unsafe {
                    let _: () = msg_send![class!(CATransaction), begin];
                    render_layer.0.display();
                    let _: () = msg_send![class!(CATransaction), commit];
                    let _: () = msg_send![class!(CATransaction), flush];
                });
            }
        })
        .map_err(|error| format!("render thread: {error}"))?;

    let wake = Box::into_raw(Box::new(wake));
    if let Some(render) = &*state.render.lock().unwrap_or_else(PoisonError::into_inner) {
        // SAFETY: `wake` stays allocated until `shut_down` has unset the callback.
        unsafe { render.set_update_callback(Some(wake_render_thread), wake.cast()) };
    }

    Ok((
        VideoView {
            view,
            layer,
            state: state.clone(),
        },
        Output { state, wake },
    ))
}

impl Drop for Output {
    fn drop(&mut self) {
        self.shut_down();
    }
}

impl Output {
    /// Stops the drawing and frees the render context. Has to happen before the mpv core is
    /// destroyed. The view stays valid and shows black from then on.
    pub(crate) fn shut_down(&mut self) {
        // Waits for a draw in progress to finish.
        let render = self
            .state
            .render
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(render) = render else { return };
        let context = self.state.gl.context;
        // SAFETY: the callback is unset before what it points to is freed; `wake` came from
        // `Box::into_raw` and is freed exactly once, because `render` is only `Some` once; the
        // context is locked and current while the render context is freed, as mpv requires.
        unsafe {
            render.set_update_callback(None, ptr::null_mut());
            drop(Box::from_raw(self.wake));
            CGLLockContext(context);
            CGLSetCurrentContext(context);
            render.free();
            CGLSetCurrentContext(ptr::null_mut());
            CGLUnlockContext(context);
        }
    }
}
