//! Step 0 web spike (PLAN.md §7): a transparent GPUI canvas over a browser `<video>` element,
//! with GPUI controls painted on top.
//!
//! Needs the GPUI patch in `gpui-web-transparent.patch`: upstream gpui_web always configures an
//! opaque canvas and ignores `WindowBackgroundAppearance`.
//!
//! Page query parameters:
//!   src=URL        media URL (direct file or HLS playlist)
//!   hls=js|native  force hls.js (MSE) or native HLS; default: native if the browser has it
//!   backend=webgpu|webgl   force a renderer; default: WebGPU with WebGL2 fallback
//!   opaque=1       keep the window opaque (shows what unpatched GPUI does)
//!
//! Publishes state on `window.__spike` for the browser test driver.
#![no_main]

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Context, Entity, MouseButton, MouseDownEvent, SharedString, Window,
    WindowBackgroundAppearance, WindowOptions, div, prelude::*, px, relative, rgb,
};
use std::borrow::Cow;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{HtmlElement, HtmlVideoElement};

#[wasm_bindgen]
extern "C" {
    /// The hls.js global, loaded by index.html before this module.
    type Hls;
    #[wasm_bindgen(constructor)]
    fn new() -> Hls;
    #[wasm_bindgen(method, js_name = loadSource)]
    fn load_source(this: &Hls, url: &str);
    #[wasm_bindgen(method, js_name = attachMedia)]
    fn attach_media(this: &Hls, media: &HtmlVideoElement);
}

fn browser_window() -> web_sys::Window {
    web_sys::window().expect("running in a browser window")
}

fn query(name: &str) -> Option<String> {
    let search = browser_window().location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get(name)
}

/// Sets `window.__spike[key] = value` for the test driver.
fn publish(key: &str, value: impl Into<JsValue>) {
    let window = browser_window();
    let name = JsValue::from_str("__spike");
    let state = js_sys::Reflect::get(&window, &name)
        .ok()
        .filter(|state| state.is_object())
        .unwrap_or_else(|| {
            let state: JsValue = js_sys::Object::new().into();
            js_sys::Reflect::set(&window, &name, &state).ok();
            state
        });
    js_sys::Reflect::set(&state, &JsValue::from_str(key), &value.into()).ok();
}

/// Creates the `<video>` beneath GPUI's canvas and starts loading `src`.
fn mount_video(src: &str) -> HtmlVideoElement {
    let document = browser_window().document().expect("document");
    let body = document.body().expect("body");
    let video: HtmlVideoElement = document
        .create_element("video")
        .expect("video element")
        .unchecked_into();
    video.set_muted(true); // lets autoplay start without a user gesture
    video.set_autoplay(true);
    video.set_attribute("playsinline", "").ok();
    video.style().set_css_text(
        "position:fixed;top:0;left:0;width:100%;height:100%;object-fit:contain;background:#000;z-index:0",
    );
    body.insert_before(&video, body.first_child().as_ref())
        .expect("inserting the video");

    // GPUI appends an unpositioned canvas to <body>; stack it above the video.
    let canvas: HtmlElement = document
        .query_selector("body > canvas")
        .ok()
        .flatten()
        .expect("GPUI's canvas exists before the launch callback runs")
        .unchecked_into();
    for (property, value) in [
        ("position", "fixed"),
        ("top", "0"),
        ("left", "0"),
        ("z-index", "1"),
    ] {
        canvas.style().set_property(property, value).ok();
    }

    let is_playlist = src.contains(".m3u8");
    let native_hls = !video
        .can_play_type("application/vnd.apple.mpegurl")
        .is_empty();
    let use_hls_js = is_playlist
        && match query("hls").as_deref() {
            Some("js") => true,
            Some("native") => false,
            _ => !native_hls,
        };
    publish("nativeHls", native_hls);
    if use_hls_js {
        let hls = Hls::new();
        hls.load_source(src);
        hls.attach_media(&video);
        std::mem::forget(hls); // lives for the page's lifetime
        publish("mode", "hls.js (MSE)");
    } else {
        video.set_src(src);
        publish("mode", if is_playlist { "native HLS" } else { "direct" });
    }
    video
}

#[derive(Clone, Copy)]
enum VideoEvent {
    Time,
    PlayState,
}

/// Hot state, read only by [`SeekBar`].
#[derive(Clone, Copy, Default)]
struct Position {
    pos: f64,
    duration: f64,
}

struct SeekBar {
    position: Entity<Position>,
    video: HtmlVideoElement,
}

const LABEL_WIDTH: f32 = 120.;
const BAR_PADDING: f32 = 12.;

fn clock(seconds: f64) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.) as u64
    } else {
        0
    };
    format!("{:02}:{:02}", total / 60, total % 60)
}

impl Render for SeekBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Position { pos, duration } = *self.position.read(cx);
        let fraction = if duration > 0. {
            (pos / duration).clamp(0., 1.) as f32
        } else {
            0.
        };
        let bar_width = f32::from(window.viewport_size().width) - 3. * BAR_PADDING - LABEL_WIDTH;
        div()
            .flex()
            .items_center()
            .gap(px(BAR_PADDING))
            .text_sm()
            .text_color(gpui::white())
            .child(
                div()
                    .id("seek")
                    .flex_1()
                    .h(px(10.))
                    .rounded_full()
                    .bg(gpui::white().opacity(0.25))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _, _| {
                            let x = f32::from(event.position.x) - BAR_PADDING;
                            this.video
                                .set_current_time((x / bar_width).clamp(0., 1.) as f64 * duration);
                        }),
                    )
                    .child(
                        div()
                            .h_full()
                            .w(relative(fraction))
                            .rounded_full()
                            .bg(rgb(0x3b82f6)),
                    ),
            )
            .child(
                div()
                    .w(px(LABEL_WIDTH))
                    .child(format!("{} / {}", clock(pos), clock(duration))),
            )
    }
}

struct Player {
    video: HtmlVideoElement,
    position: Entity<Position>,
    seek_bar: Entity<SeekBar>,
    paused: bool,
    clicks: u32,
    mode: SharedString,
    announced_ready: bool,
}

impl Player {
    fn new(video: HtmlVideoElement, mode: SharedString, cx: &mut Context<Self>) -> Self {
        // DOM events are forwarded to the UI through a channel, like mpv events on native.
        let (events_tx, mut events) = mpsc::unbounded();
        for (name, event) in [
            ("timeupdate", VideoEvent::Time),
            ("durationchange", VideoEvent::Time),
            ("play", VideoEvent::PlayState),
            ("pause", VideoEvent::PlayState),
        ] {
            let events_tx = events_tx.clone();
            let listener = Closure::<dyn FnMut()>::new(move || {
                events_tx.unbounded_send(event).ok();
            });
            video
                .add_event_listener_with_callback(name, listener.as_ref().unchecked_ref())
                .ok();
            listener.forget(); // lives for the page's lifetime
        }
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |this, cx| this.on_video_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        let position = cx.new(|_| Position::default());
        let seek_bar = cx.new(|cx| {
            cx.observe(&position, |_, _, cx| cx.notify()).detach();
            SeekBar {
                position: position.clone(),
                video: video.clone(),
            }
        });
        Self {
            paused: video.paused(),
            video,
            position,
            seek_bar,
            clicks: 0,
            mode,
            announced_ready: false,
        }
    }

    fn on_video_event(&mut self, event: VideoEvent, cx: &mut Context<Self>) {
        match event {
            VideoEvent::Time => {
                let (pos, duration) = (self.video.current_time(), self.video.duration());
                self.position.update(cx, |position, cx| {
                    *position = Position { pos, duration };
                    cx.notify();
                });
            }
            VideoEvent::PlayState => {
                self.paused = self.video.paused();
                publish("paused", self.paused);
                cx.notify();
            }
        }
    }

    fn toggle_pause(&mut self) {
        self.clicks += 1;
        publish("clicks", self.clicks);
        if self.video.paused() {
            let _ = self.video.play(); // promise: play/pause events report the outcome
        } else {
            self.video.pause().ok();
        }
    }

    /// Fullscreens the whole page (video and canvas together). GPUI's own
    /// `Window::toggle_fullscreen` fullscreens only the canvas, which hides the video.
    fn toggle_fullscreen(&mut self) {
        let Some(document) = browser_window().document() else {
            return;
        };
        if document.fullscreen_element().is_some() {
            document.exit_fullscreen();
        } else if let Some(root) = document.document_element() {
            let outcome = root.request_fullscreen();
            publish(
                "fullscreenRequest",
                if outcome.is_ok() { "ok" } else { "threw" },
            );
        }
    }
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.announced_ready {
            self.announced_ready = true;
            publish(
                "readyMs",
                browser_window()
                    .performance()
                    .map_or(0., |performance| performance.now()),
            );
        }
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded_md()
                .bg(rgb(0x2563eb))
                .cursor_pointer()
                .child(label)
        };
        // No background on the root: the canvas is transparent wherever GPUI paints nothing.
        div()
            .size_full()
            .relative()
            .text_color(gpui::white())
            .child(div().absolute().inset_0().occlude().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.toggle_pause()),
            ))
            .child(
                div()
                    .absolute()
                    .top_3()
                    .left_3()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(gpui::black().opacity(0.6))
                    .text_sm()
                    .child(format!(
                        "{} · {} · GPUI clicks: {}",
                        if self.paused { "paused" } else { "playing" },
                        self.mode,
                        self.clicks
                    )),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .occlude()
                    .p(px(BAR_PADDING))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .bg(gpui::black().opacity(0.55))
                    .child(self.seek_bar.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                button("play-pause", if self.paused { "Play" } else { "Pause" })
                                    .on_click(cx.listener(|this, _, _, _| this.toggle_pause())),
                            )
                            .child(div().flex_1())
                            .child(
                                button("fullscreen", "Fullscreen").on_click(
                                    cx.listener(|this, _, _, _| this.toggle_fullscreen()),
                                ),
                            ),
                    ),
            )
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    let backend = match query("backend").as_deref() {
        Some("webgpu") => gpui_platform::WebBackendPreference::WebGpu,
        Some("webgl") => gpui_platform::WebBackendPreference::WebGl,
        _ => gpui_platform::WebBackendPreference::Auto,
    };
    gpui_platform::application_with_web_backend(backend).run(|cx: &mut App| {
        let font = include_bytes!("../.zed/assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf");
        if let Err(error) = cx
            .text_system()
            .add_fonts(vec![Cow::Borrowed(font.as_slice())])
        {
            web_sys::console::error_1(&format!("failed to load fonts: {error:#}").into());
            return;
        }
        let video = mount_video(&query("src").unwrap_or_default());
        let mode: SharedString = js_sys::Reflect::get(&browser_window(), &"__spike".into())
            .ok()
            .and_then(|state| js_sys::Reflect::get(&state, &"mode".into()).ok())
            .and_then(|mode| mode.as_string())
            .unwrap_or_default()
            .into();
        let window_background = if query("opaque").is_some() {
            WindowBackgroundAppearance::Opaque
        } else {
            WindowBackgroundAppearance::Transparent
        };
        cx.open_window(
            WindowOptions {
                window_background,
                ..Default::default()
            },
            |_, cx| cx.new(|cx| Player::new(video, mode, cx)),
        )
        .expect("opening the GPUI window");
        cx.activate(true);
    });
}
