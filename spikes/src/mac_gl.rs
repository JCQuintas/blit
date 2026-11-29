//! macOS video surface for the spike: an `NSView` hosting a `CAOpenGLLayer` subclass that mpv's
//! render API draws into, on a dedicated render thread.
//!
//! mpv 0.42 ignores `--wid` on macOS (its Swift backend always opens its own NSWindow), so the
//! render API with a host-owned CGL context is the only way to embed. Modelled on mpv's own
//! cocoa-cb host (`video/out/mac/gl_layer.swift`, `osdep/mac/libmpv_helper.swift`).
#![allow(deprecated)] // OpenGL is deprecated on macOS; it is still the only render-API backend there.

use crate::mpv::{
    Mpv, RENDER_API_TYPE_OPENGL, RENDER_PARAM_API_TYPE, RENDER_PARAM_FLIP_Y,
    RENDER_PARAM_OPENGL_FBO, RENDER_PARAM_OPENGL_INIT_PARAMS, mpv_opengl_fbo,
    mpv_opengl_init_params, mpv_render_context, mpv_render_context_create, mpv_render_context_free,
    mpv_render_context_render, mpv_render_context_report_swap,
    mpv_render_context_set_update_callback, mpv_render_param,
};
use gpui::{AnyElement, App, NativeView, Window, prelude::*};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, class, define_class, msg_send,
    rc::{Allocated, Retained, autoreleasepool},
    runtime::{AnyObject, NSObject},
};
use objc2_core_foundation::CFTimeInterval;
use objc2_core_video::CVTimeStamp;
use objc2_open_gl::{
    CGLChoosePixelFormat, CGLContextObj, CGLContextParameter, CGLCreateContext, CGLError,
    CGLFlushDrawable, CGLLockContext, CGLOpenGLProfile, CGLPixelFormatAttribute, CGLPixelFormatObj,
    CGLRetainContext, CGLRetainPixelFormat, CGLSetCurrentContext, CGLSetParameter,
    CGLUnlockContext,
};
use objc2_quartz_core::{CALayer, CAOpenGLLayer};
use std::{
    ffi::{c_char, c_int, c_void},
    ptr::{self, NonNull},
    sync::{
        Arc,
        atomic::{AtomicI32, AtomicPtr, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
};

#[link(name = "OpenGL", kind = "framework")]
unsafe extern "C" {
    fn glGetIntegerv(pname: u32, params: *mut i32);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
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

unsafe extern "C" fn get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // OpenGL.framework is linked into the process, so its symbols resolve globally.
    unsafe { dlsym(RTLD_DEFAULT, name) }
}

/// State shared between the layer (and CoreAnimation's copies of it) and the host.
pub struct Shared {
    render: AtomicPtr<mpv_render_context>,
    /// CAOpenGLLayer owns FBO 0 yet sometimes reports it; mpv's host keeps the last non-zero id.
    fbo: AtomicI32,
    /// Frames drawn by the layer.
    pub frames: AtomicU64,
    /// Last drawable size in device pixels.
    pub width: AtomicI32,
    pub height: AtomicI32,
}

#[derive(Clone)]
struct Ivars {
    ctx: CGLContextObj,
    pix: CGLPixelFormatObj,
    shared: Arc<Shared>,
}

define_class!(
    // SAFETY: CAOpenGLLayer is designed to be subclassed through exactly these overrides, and
    // `MpvLayer` has no `Drop` impl.
    #[unsafe(super(CAOpenGLLayer, CALayer, NSObject))]
    #[thread_kind = AllocAnyThread]
    #[name = "BlitfinSpikeMpvLayer"]
    #[ivars = Ivars]
    struct MpvLayer;

    impl MpvLayer {
        #[unsafe(method(canDrawInCGLContext:pixelFormat:forLayerTime:displayTime:))]
        fn can_draw(
            &self,
            _ctx: CGLContextObj,
            _pf: CGLPixelFormatObj,
            _t: CFTimeInterval,
            _ts: *const CVTimeStamp,
        ) -> bool {
            true
        }

        #[unsafe(method(drawInCGLContext:pixelFormat:forLayerTime:displayTime:))]
        fn draw(&self, ctx: CGLContextObj, _pf: CGLPixelFormatObj, _t: CFTimeInterval, _ts: *const CVTimeStamp) {
            self.render(ctx);
        }

        // "copy" methods return +1; CoreAnimation balances them with release*.
        #[unsafe(method(copyCGLPixelFormatForDisplayMask:))]
        fn copy_pixel_format(&self, _mask: u32) -> CGLPixelFormatObj {
            unsafe { CGLRetainPixelFormat(self.ivars().pix) }
        }

        #[unsafe(method(copyCGLContextForPixelFormat:))]
        fn copy_context(&self, _pf: CGLPixelFormatObj) -> CGLContextObj {
            unsafe { CGLRetainContext(self.ivars().ctx) }
        }

        // CoreAnimation makes presentation copies of layers through this initializer; without it
        // the copy would have no ivars.
        #[unsafe(method_id(initWithLayer:))]
        fn init_with_layer(this: Allocated<Self>, layer: &AnyObject) -> Retained<Self> {
            let is_ours: bool = unsafe { msg_send![layer, isKindOfClass: Self::class()] };
            assert!(is_ours, "initWithLayer: called with a foreign layer");
            // SAFETY: checked above that `layer` is an MpvLayer.
            let other = unsafe { &*(layer as *const AnyObject).cast::<MpvLayer>() };
            let this = this.set_ivars(other.ivars().clone());
            unsafe { msg_send![super(this), initWithLayer: layer] }
        }
    }
);

impl MpvLayer {
    /// Runs with `ctx` current (CoreAnimation makes it so), on the render thread or the main thread.
    fn render(&self, ctx: CGLContextObj) {
        let shared = &self.ivars().shared;
        let render = shared.render.load(Relaxed);
        unsafe {
            CGLLockContext(ctx);
            let mut bound = 0;
            glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &mut bound);
            if bound != 0 {
                shared.fbo.store(bound, Relaxed);
            }
            let mut viewport = [0i32; 4];
            glGetIntegerv(GL_VIEWPORT, viewport.as_mut_ptr());
            shared.width.store(viewport[2], Relaxed);
            shared.height.store(viewport[3], Relaxed);

            if render.is_null() {
                glClearColor(0., 0., 0., 1.);
                glClear(GL_COLOR_BUFFER_BIT);
            } else {
                let mut fbo = mpv_opengl_fbo {
                    fbo: shared.fbo.load(Relaxed),
                    w: viewport[2],
                    h: viewport[3],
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
                // Blocks until the frame's target time (default BLOCK_FOR_TARGET_TIME), which is
                // why this must not run on the UI thread in steady state.
                mpv_render_context_render(render, params.as_mut_ptr());
            }
            CGLFlushDrawable(ctx);
            CGLUnlockContext(ctx);
            if !render.is_null() {
                mpv_render_context_report_swap(render);
            }
        }
        shared.frames.fetch_add(1, Relaxed);
    }
}

struct SendLayer(Retained<MpvLayer>);
// SAFETY: CALayer may be displayed from a background thread inside a CATransaction (IINA and
// mpv's cocoa-cb both do so); GL access is serialized with CGLLockContext.
unsafe impl Send for SendLayer {}

unsafe extern "C" fn on_mpv_update(ctx: *mut c_void) {
    // Called from arbitrary mpv threads; must not call back into mpv. Just wake the render thread.
    let wake = unsafe { &*ctx.cast::<mpsc::SyncSender<()>>() };
    let _ = wake.try_send(());
}

pub struct GlHost {
    /// Hand this to `gpui::NativeView::new`.
    pub view: Retained<AnyObject>,
    pub shared: Arc<Shared>,
    layer: Retained<MpvLayer>,
    ctx: CGLContextObj,
}

/// What `video.rs` drives on every platform: the surface mpv renders to, placed under GPUI.
pub struct Host {
    gl: GlHost,
    native_view: NativeView,
}

impl Host {
    /// `NativeView` composites the NSView beneath GPUI content even in an opaque window.
    pub const TRANSPARENT_WINDOW: bool = false;

    pub fn new(mpv: &Arc<Mpv>, window: &mut Window, cx: &mut App) -> Self {
        mpv.set("vo", "libmpv");
        let gl = GlHost::new(mpv, window.scale_factor() as f64);
        // SAFETY: `gl.view` is a live NSView that is in no view hierarchy yet, and windows are
        // created on the main thread.
        let native_view = unsafe { NativeView::new(NonNull::from(&*gl.view).cast(), window, cx) }
            .expect("macOS windows composite native views");
        native_view.set_background(gpui::black(), cx);
        Self { gl, native_view }
    }

    pub fn kind(&self) -> &'static str {
        "macos: render API (OpenGL) on a CAOpenGLLayer under gpui::NativeView"
    }

    pub fn element(&self) -> AnyElement {
        self.native_view.clone().into_any_element()
    }

    pub fn sync(&self, window: &Window) {
        self.gl.set_scale(window.scale_factor() as f64);
    }

    pub fn frames(&self) -> u64 {
        self.gl.shared.frames.load(Relaxed)
    }

    pub fn size(&self) -> (i32, i32) {
        (
            self.gl.shared.width.load(Relaxed),
            self.gl.shared.height.load(Relaxed),
        )
    }

    pub fn shutdown(&self) {
        self.gl.shutdown();
    }

    /// The hosted NSView, for the scripted run's synthesized clicks and window calls.
    pub fn ns_view(&self) -> Retained<AnyObject> {
        self.gl.view.clone()
    }
}

fn cgl(what: &str, err: CGLError) {
    assert!(err.0 == 0, "{what} failed: CGLError {}", err.0);
}

impl GlHost {
    /// Must be called on the main thread. `scale` is the window's backing scale factor.
    pub fn new(mpv: &Mpv, scale: f64) -> Self {
        let attrs = [
            CGLPixelFormatAttribute::CGLPFAOpenGLProfile,
            CGLPixelFormatAttribute(CGLOpenGLProfile::CGLOGLPVersion_3_2_Core.0),
            CGLPixelFormatAttribute::CGLPFAAccelerated,
            CGLPixelFormatAttribute::CGLPFADoubleBuffer,
            CGLPixelFormatAttribute::CGLPFAAllowOfflineRenderers,
            CGLPixelFormatAttribute::CGLPFASupportsAutomaticGraphicsSwitching,
            CGLPixelFormatAttribute(0),
        ];
        let mut pix: CGLPixelFormatObj = ptr::null_mut();
        let mut ctx: CGLContextObj = ptr::null_mut();
        let mut count = 0;
        let mut render: *mut mpv_render_context = ptr::null_mut();
        unsafe {
            cgl(
                "CGLChoosePixelFormat",
                CGLChoosePixelFormat(
                    NonNull::from(&attrs[0]),
                    NonNull::from(&mut pix),
                    NonNull::from(&mut count),
                ),
            );
            cgl(
                "CGLCreateContext",
                CGLCreateContext(pix, ptr::null_mut(), NonNull::from(&mut ctx)),
            );
            let mut swap_interval = 1;
            CGLSetParameter(
                ctx,
                CGLContextParameter::CGLCPSwapInterval,
                NonNull::from(&mut swap_interval),
            );

            // The render context (and its videotoolbox GL interop) binds to the current CGL context.
            CGLSetCurrentContext(ctx);
            let mut init = mpv_opengl_init_params {
                get_proc_address: Some(get_proc_address),
                get_proc_address_ctx: ptr::null_mut(),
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
                mpv_render_param {
                    kind: 0,
                    data: ptr::null_mut(),
                },
            ];
            let code = mpv_render_context_create(&mut render, mpv.0, params.as_mut_ptr());
            assert!(code >= 0, "mpv_render_context_create failed: {code}");
            CGLSetCurrentContext(ptr::null_mut());
        }

        let shared = Arc::new(Shared {
            render: AtomicPtr::new(render),
            fbo: AtomicI32::new(1),
            frames: AtomicU64::new(0),
            width: AtomicI32::new(0),
            height: AtomicI32::new(0),
        });
        let this = MpvLayer::alloc().set_ivars(Ivars {
            ctx,
            pix,
            shared: shared.clone(),
        });
        let layer: Retained<MpvLayer> = unsafe { msg_send![super(this), init] };
        layer.setAsynchronous(false);
        layer.setNeedsDisplayOnBoundsChange(true);
        layer.setOpaque(true);
        layer.setContentsScale(scale);

        // Layer-hosting view: set the layer first, then wantsLayer.
        let view: Retained<AnyObject> = unsafe {
            let view: Allocated<AnyObject> = msg_send![class!(NSView), alloc];
            let view: Retained<AnyObject> = msg_send![view, init];
            let _: () = msg_send![&*view, setLayer: &*layer];
            let _: () = msg_send![&*view, setWantsLayer: true];
            view
        };

        let (wake, wakeups) = mpsc::sync_channel::<()>(1);
        let render_layer = SendLayer(layer.clone());
        std::thread::Builder::new()
            .name("mpv-render".into())
            .spawn(move || {
                let render_layer = render_layer;
                while wakeups.recv().is_ok() {
                    autoreleasepool(|_| unsafe {
                        let _: () = msg_send![class!(CATransaction), begin];
                        render_layer.0.display();
                        let _: () = msg_send![class!(CATransaction), commit];
                        let _: () = msg_send![class!(CATransaction), flush];
                    });
                }
            })
            .expect("spawning the render thread");
        // Leaked on purpose: lives as long as the render context can call back.
        let wake = Box::into_raw(Box::new(wake));
        unsafe { mpv_render_context_set_update_callback(render, Some(on_mpv_update), wake.cast()) };

        Self {
            view,
            shared,
            layer,
            ctx,
        }
    }

    pub fn set_scale(&self, scale: f64) {
        if self.layer.contentsScale() != scale {
            self.layer.setContentsScale(scale);
        }
    }

    /// Frees the render context. Must happen before the mpv core is destroyed.
    pub fn shutdown(&self) {
        let render = self.shared.render.swap(ptr::null_mut(), Relaxed);
        if render.is_null() {
            return;
        }
        unsafe {
            mpv_render_context_set_update_callback(render, None, ptr::null_mut());
            CGLLockContext(self.ctx);
            CGLSetCurrentContext(self.ctx);
            mpv_render_context_free(render);
            CGLSetCurrentContext(ptr::null_mut());
            CGLUnlockContext(self.ctx);
        }
    }
}
