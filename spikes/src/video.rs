//! Step 0 video spike (PLAN.md §7), macOS path: libmpv's render API draws into a CAOpenGLLayer
//! that GPUI composites beneath its own content through `gpui::NativeView`; GPUI controls are
//! painted on top.
//!
//! env:  SPIKE_URL          media URL (e.g. a Jellyfin direct-play URL)
//!       SPIKE_HTTP_HEADER  optional "Name: value" header for mpv (keeps the token out of argv/URL)
//! args: --auto             scripted run: resize sweep, fullscreen, minimize/restore, pause, seek;
//!                          prints one JSON line of stats per stage, then quits
//!       --shots DIR        with --auto: screenshot the window region at each stage into DIR

#[cfg(target_os = "macos")]
mod mac_gl;
#[cfg(target_os = "macos")]
mod mpv;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!(
        "video spike: only the macOS path is implemented (see docs/spike/ for other platforms)"
    );
}

#[cfg(target_os = "macos")]
fn main() {
    app::run();
}

#[cfg(target_os = "macos")]
mod app {
    use crate::{
        mac_gl::GlHost,
        mpv::{Event, FORMAT_DOUBLE, FORMAT_FLAG, Mpv},
    };
    use futures::{StreamExt as _, channel::mpsc};
    use gpui::{
        App, AsyncWindowContext, Bounds, Context, Entity, MouseButton, MouseDownEvent, NativeView,
        SharedString, TitlebarOptions, WeakEntity, Window, WindowBounds, WindowOptions, div, point,
        prelude::*, px, relative, rgb, size,
    };
    use objc2::{msg_send, runtime::AnyObject};
    use std::{
        cell::Cell,
        path::PathBuf,
        ptr::{self, NonNull},
        rc::Rc,
        sync::{Arc, atomic::Ordering::Relaxed},
        time::Duration,
    };

    struct Args {
        url: String,
        header: Option<String>,
        auto: bool,
        shots: Option<PathBuf>,
    }

    /// Hot state: changes several times per second, read only by [`SeekBar`] (PLAN.md §4.4).
    #[derive(Clone, Copy, Default)]
    struct Position {
        pos: f64,
        duration: f64,
    }

    /// The only view that re-renders on a position tick.
    struct SeekBar {
        position: Entity<Position>,
        mpv: Arc<Mpv>,
        renders: Rc<Cell<usize>>,
    }

    /// Width reserved for the time label, used to map a click on the bar to a fraction.
    const LABEL_WIDTH: f32 = 120.;
    const BAR_PADDING: f32 = 12.;

    impl SeekBar {
        fn new(
            position: Entity<Position>,
            mpv: Arc<Mpv>,
            renders: Rc<Cell<usize>>,
            cx: &mut Context<Self>,
        ) -> Self {
            cx.observe(&position, |_, _, cx| cx.notify()).detach();
            Self {
                position,
                mpv,
                renders,
            }
        }
    }

    fn clock(seconds: f64) -> String {
        let total = seconds.max(0.) as u64;
        format!("{:02}:{:02}", total / 60, total % 60)
    }

    impl Render for SeekBar {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let Position { pos, duration } = *self.position.read(cx);
            let fraction = if duration > 0. {
                (pos / duration).clamp(0., 1.) as f32
            } else {
                0.
            };
            let bar_width =
                f32::from(window.viewport_size().width) - 3. * BAR_PADDING - LABEL_WIDTH;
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
                                let target = (x / bar_width).clamp(0., 1.) as f64 * duration;
                                this.mpv
                                    .command(&["seek", &target.to_string(), "absolute+exact"]);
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
                .child(div().w(px(LABEL_WIDTH)).child(format!(
                    "{} / {}",
                    clock(pos),
                    clock(duration)
                )))
        }
    }

    struct Player {
        video: NativeView,
        host: GlHost,
        mpv: Arc<Mpv>,
        position: Entity<Position>,
        seek_bar: Entity<SeekBar>,
        seek_bar_renders: Rc<Cell<usize>>,
        renders: usize,
        paused: bool,
        buffering: bool,
        info: SharedString,
    }

    impl Player {
        fn new(args: Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
            let mut options = vec![
                ("vo", "libmpv"),
                ("hwdec", "auto-safe"),
                ("mute", "yes"), // the spike runs unattended; stay silent
                ("keep-open", "yes"),
                ("terminal", "yes"),
                ("msg-level", "all=warn"),
            ];
            if let Some(header) = &args.header {
                options.push(("http-header-fields", header));
            }
            let mpv = Arc::new(Mpv::new(&options));
            for name in ["time-pos", "duration"] {
                mpv.observe(name, FORMAT_DOUBLE);
            }
            for name in ["pause", "paused-for-cache"] {
                mpv.observe(name, FORMAT_FLAG);
            }

            let host = GlHost::new(&mpv, window.scale_factor() as f64);
            // SAFETY: `host.view` is a live NSView that is in no view hierarchy yet, and windows
            // are created on the main thread.
            let video = unsafe { NativeView::new(NonNull::from(&*host.view).cast(), window, cx) }
                .expect("macOS windows composite native views");
            video.set_background(gpui::black(), cx);

            // mpv events arrive on their own thread and are forwarded to the UI thread.
            let (events_tx, mut events) = mpsc::unbounded();
            std::thread::Builder::new()
                .name("mpv-events".into())
                .spawn({
                    let mpv = mpv.clone();
                    move || loop {
                        match mpv.wait_event(-1.) {
                            Event::Shutdown => break,
                            Event::None | Event::Other => {}
                            event => {
                                if events_tx.unbounded_send(event).is_err() {
                                    break;
                                }
                            }
                        }
                    }
                })
                .expect("spawning the mpv event thread");
            cx.spawn(async move |this, cx| {
                while let Some(event) = events.next().await {
                    if this
                        .update(cx, |this, cx| this.on_mpv_event(event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();

            if args.auto {
                let shots = args.shots.clone();
                cx.spawn_in(window, async move |this, cx| script(this, cx, shots).await)
                    .detach();
            }

            mpv.command(&["loadfile", &args.url]);

            let position = cx.new(|_| Position::default());
            let seek_bar_renders = Rc::new(Cell::new(0));
            let seek_bar = cx.new(|cx| {
                SeekBar::new(position.clone(), mpv.clone(), seek_bar_renders.clone(), cx)
            });
            Self {
                video,
                host,
                mpv,
                position,
                seek_bar,
                seek_bar_renders,
                renders: 0,
                paused: false,
                buffering: false,
                info: "loading…".into(),
            }
        }

        fn on_mpv_event(&mut self, event: Event, cx: &mut Context<Self>) {
            match event {
                Event::Double(name, value) => self.position.update(cx, |position, cx| {
                    match name.as_str() {
                        "time-pos" => position.pos = value,
                        _ => position.duration = value,
                    }
                    cx.notify();
                }),
                Event::Flag(name, value) => {
                    match name.as_str() {
                        "pause" => self.paused = value,
                        _ => self.buffering = value,
                    }
                    cx.notify();
                }
                Event::FileLoaded | Event::VideoReconfig | Event::PlaybackRestart => {
                    let get = |name| self.mpv.get(name).unwrap_or_else(|| "?".into());
                    self.info = format!(
                        "{} {}x{} · {} · hwdec {}",
                        get("video-format"),
                        get("video-params/w"),
                        get("video-params/h"),
                        get("video-params/gamma"),
                        get("hwdec-current"),
                    )
                    .into();
                    cx.notify();
                }
                _ => {}
            }
        }

        fn toggle_pause(&mut self) {
            self.mpv.command(&["cycle", "pause"]);
        }

        /// One JSON object with everything the spike report needs.
        fn stats(&self, stage: &str, window: &Window) -> String {
            let get = |name: &str| self.mpv.get(name).unwrap_or_else(|| "n/a".into());
            let bounds = window.bounds();
            let mut out = format!("{{\"stage\":\"{stage}\"");
            for name in [
                "time-pos",
                "pause",
                "frame-drop-count",
                "decoder-frame-drop-count",
                "vo-delayed-frame-count",
                "mistimed-frame-count",
                "estimated-vf-fps",
                "container-fps",
                "hwdec-current",
                "video-format",
                "video-params/pixelformat",
                "video-params/hw-pixelformat",
                "video-params/primaries",
                "video-params/gamma",
                "video-out-params/primaries",
                "video-out-params/gamma",
                "current-vo",
            ] {
                out += &format!(",\"{name}\":\"{}\"", get(name));
            }
            out += &format!(
                ",\"layer-frames\":{},\"layer-px\":\"{}x{}\",\"window-pt\":\"{}x{}\",\"scale\":{},\"fullscreen\":{},\"player-renders\":{},\"seekbar-renders\":{}}}",
                self.host.shared.frames.load(Relaxed),
                self.host.shared.width.load(Relaxed),
                self.host.shared.height.load(Relaxed),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
                window.scale_factor(),
                window.is_fullscreen(),
                self.renders,
                self.seek_bar_renders.get(),
            );
            out
        }
    }

    impl Render for Player {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            self.host.set_scale(window.scale_factor() as f64);
            let state = if self.buffering {
                "buffering"
            } else if self.paused {
                "paused"
            } else {
                "playing"
            };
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
            div()
                .size_full()
                .relative()
                .bg(gpui::black())
                .child(div().absolute().inset_0().child(self.video.clone()))
                // Painted after the video and taking mouse input, so GPUI (not the NSView) gets
                // pointer events over the video: click toggles pause.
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
                        .text_color(gpui::white())
                        .child(format!("{state} · {}", self.info)),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .occlude()
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .bg(gpui::black().opacity(0.55))
                        .text_color(gpui::white())
                        .child(self.seek_bar.clone())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    button(
                                        "play-pause",
                                        if self.paused { "Play" } else { "Pause" },
                                    )
                                    .on_click(cx.listener(|this, _, _, _| this.toggle_pause())),
                                )
                                .child(div().flex_1())
                                .child(button("fullscreen", "Fullscreen").on_click(
                                    cx.listener(|_, _, window, _| window.toggle_fullscreen()),
                                )),
                        ),
                )
        }
    }

    async fn sleep(cx: &AsyncWindowContext, ms: u64) {
        cx.background_executor()
            .timer(Duration::from_millis(ms))
            .await;
    }

    /// Records stats (and a screenshot of the window region) for one stage of the scripted run.
    fn stage(
        name: &str,
        shots: &Option<PathBuf>,
        this: &WeakEntity<Player>,
        cx: &mut AsyncWindowContext,
    ) {
        this.update_in(cx, |this, window, _| {
            println!("{}", this.stats(name, window));
            if let Some(dir) = shots {
                let bounds = window.bounds();
                let rect = format!(
                    "-R{},{},{},{}",
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height)
                );
                let path = dir.join(format!("{name}.png"));
                // Fire and forget: must not block the UI thread.
                if let Err(error) = std::process::Command::new("screencapture")
                    .arg("-x")
                    .arg(rect)
                    .arg(path)
                    .spawn()
                {
                    eprintln!("screencapture: {error}");
                }
            }
        })
        .ok();
    }

    async fn script(this: WeakEntity<Player>, cx: &mut AsyncWindowContext, shots: Option<PathBuf>) {
        // Wait for frames to flow (bounded).
        for _ in 0..150 {
            sleep(cx, 100).await;
            let frames = this
                .update(cx, |this, _| this.host.shared.frames.load(Relaxed))
                .unwrap_or(0);
            if frames > 10 {
                break;
            }
        }
        sleep(cx, 4000).await;
        stage("1-windowed", &shots, &this, cx);
        sleep(cx, 400).await;

        // Programmatic resize sweep (not the same code path as a user's live resize drag).
        for step in 0..40u32 {
            let t = step as f32 / 40. * std::f32::consts::TAU;
            let (w, h) = (960. + 300. * t.sin(), 600. + 180. * (2. * t).sin());
            this.update_in(cx, |_, window, _| window.resize(size(px(w), px(h))))
                .ok();
            sleep(cx, 50).await;
            if step == 10 || step == 30 {
                stage(&format!("2-resizing-{step}"), &shots, &this, cx);
            }
        }
        sleep(cx, 1500).await;
        stage("3-after-resize", &shots, &this, cx);
        sleep(cx, 400).await;

        this.update_in(cx, |_, window, _| window.toggle_fullscreen())
            .ok();
        sleep(cx, 3500).await;
        stage("4-fullscreen", &shots, &this, cx);
        sleep(cx, 400).await;
        this.update_in(cx, |_, window, _| window.toggle_fullscreen())
            .ok();
        sleep(cx, 3500).await;
        stage("5-windowed-again", &shots, &this, cx);
        sleep(cx, 400).await;

        this.update_in(cx, |_, window, _| window.minimize_window())
            .ok();
        sleep(cx, 2500).await;
        stage("6-minimized", &None, &this, cx);
        this.update(cx, |this, _| unsafe {
            let ns_window: *mut AnyObject = msg_send![&*this.host.view, window];
            if !ns_window.is_null() {
                let _: () = msg_send![ns_window, deminiaturize: ptr::null::<AnyObject>()];
            }
        })
        .ok();
        sleep(cx, 2500).await;
        stage("7-restored", &shots, &this, cx);
        sleep(cx, 400).await;

        this.update(cx, |this, _| this.mpv.set("pause", "yes")).ok();
        sleep(cx, 800).await;
        stage("8-paused", &shots, &this, cx);
        sleep(cx, 400).await;
        this.update(cx, |this, _| {
            this.mpv.command(&["seek", "22", "absolute+exact"]);
            this.mpv.set("pause", "no");
        })
        .ok();
        sleep(cx, 2500).await;
        stage("9-after-seek", &shots, &this, cx);
        sleep(cx, 400).await;

        // Orderly teardown: render context first, then let the event thread see SHUTDOWN, then
        // destroy the core.
        this.update(cx, |this, _| {
            this.host.shutdown();
            this.mpv.command(&["quit"]);
        })
        .ok();
        sleep(cx, 400).await;
        this.update(cx, |this, _| this.mpv.destroy()).ok();
        cx.update(|_, cx| cx.quit()).ok();
    }

    pub fn run() {
        let flags: Vec<String> = std::env::args().skip(1).collect();
        let args = Args {
            url: std::env::var("SPIKE_URL").expect("set SPIKE_URL to a media URL"),
            header: std::env::var("SPIKE_HTTP_HEADER").ok(),
            auto: flags.iter().any(|flag| flag == "--auto"),
            shots: flags
                .iter()
                .position(|flag| flag == "--shots")
                .and_then(|i| flags.get(i + 1))
                .map(PathBuf::from),
        };
        gpui_platform::application().run(move |cx: &mut App| {
            let bounds = Bounds {
                origin: point(px(80.), px(80.)),
                size: size(px(960.), px(600.)),
            };
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("blitfin video spike".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| Player::new(args, window, cx)),
            )
            .expect("opening the spike window");
            cx.activate(true);
        });
    }
}
