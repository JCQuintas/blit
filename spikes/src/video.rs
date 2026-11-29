//! Step 0 video spike (PLAN.md §7): libmpv video on a platform surface beneath GPUI, with GPUI
//! controls painted on top.
//!
//! - macOS: render API on a CAOpenGLLayer composited through `gpui::NativeView` (`mac_gl.rs`).
//! - Linux, Wayland: render API on our own `wl_subsurface` below GPUI's surface (`linux_host.rs`).
//! - Linux, X11: mpv `wid` child window. It covers GPUI, so this path shows mpv's OSD instead.
//!
//! env:  SPIKE_URL          media URL or file (e.g. a Jellyfin direct-play URL)
//!       SPIKE_HTTP_HEADER  optional "Name: value" header for mpv (keeps the token out of argv/URL)
//! args: --auto             scripted run: resize sweep, fullscreen, pause, seek (plus clicks and
//!                          minimize/restore on macOS); prints one JSON line per stage, then quits
//!       --shots DIR        with --auto: screenshot each stage into DIR
//!                          (macOS: the window region; Linux: the whole output, through `grim`)

#[cfg(target_os = "linux")]
mod linux_host;
#[cfg(target_os = "macos")]
mod mac_gl;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod mpv;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn main() {
    eprintln!("video spike: no path for this platform yet (see docs/decisions/0005)");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn main() {
    app::run();
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod app {
    #[cfg(target_os = "linux")]
    use crate::linux_host::Host;
    #[cfg(target_os = "macos")]
    use crate::mac_gl::Host;
    use crate::mpv::{Event, FORMAT_DOUBLE, FORMAT_FLAG, Mpv};
    use futures::{StreamExt as _, channel::mpsc};
    use gpui::{
        App, AsyncWindowContext, Bounds, Context, Entity, MouseButton, MouseDownEvent,
        SharedString, TitlebarOptions, WeakEntity, Window, WindowBackgroundAppearance,
        WindowBounds, WindowOptions, div, point, prelude::*, px, relative, rgb, size,
    };
    use std::{
        cell::Cell,
        path::{Path, PathBuf},
        rc::Rc,
        sync::Arc,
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
        host: Host,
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

            // Chooses the video output and creates the surface. Must come before `loadfile`.
            let host = Host::new(&mpv, window, cx);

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
            let mut out = format!("{{\"stage\":\"{stage}\",\"host\":\"{}\"", self.host.kind());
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
                "current-gpu-context",
            ] {
                out += &format!(",\"{name}\":\"{}\"", get(name));
            }
            let (rss_mb, cpu_pct) = process_usage();
            let (width, height) = self.host.size();
            out += &format!(
                ",\"rss-mb\":{rss_mb:.0},\"cpu-pct\":{cpu_pct},\"layer-frames\":{},\"layer-px\":\"{width}x{height}\",\"window-pt\":\"{}x{}\",\"scale\":{},\"fullscreen\":{},\"player-renders\":{},\"seekbar-renders\":{}}}",
                self.host.frames(),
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
            self.host.sync(window);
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
                // Where the window is transparent, the video region must stay unpainted.
                .when(!Host::TRANSPARENT_WINDOW, |root| root.bg(gpui::black()))
                .child(div().absolute().inset_0().child(self.host.element()))
                // Painted after the video and taking mouse input, so GPUI (not the video surface)
                // gets pointer events over the video: click toggles pause.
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
                        .p(px(BAR_PADDING))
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

    /// Resident memory (MB) and CPU % of this process as `ps` reports them. Rough, but enough here.
    fn process_usage() -> (f64, f64) {
        let pid = std::process::id().to_string();
        let text = std::process::Command::new("ps")
            .args(["-o", "rss=,%cpu=", "-p", &pid])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        let mut numbers = text
            .split_whitespace()
            .filter_map(|part| part.parse::<f64>().ok());
        (
            numbers.next().unwrap_or(0.) / 1024.,
            numbers.next().unwrap_or(0.),
        )
    }

    /// Sends a left click at `x`,`y` (points from the window's bottom-left corner) through AppKit's
    /// normal dispatch, `-[NSWindow sendEvent:]`. Hit-testing between GPUI's view and the native
    /// video view then runs exactly as for a real click, without touching the user's cursor.
    ///
    /// Must be called outside any GPUI update, because the event re-enters GPUI.
    #[cfg(target_os = "macos")]
    fn click(view: &objc2::runtime::AnyObject, x: f64, y: f64) {
        use objc2::{class, msg_send, runtime::AnyObject};
        unsafe {
            let ns_window: *mut AnyObject = msg_send![view, window];
            if ns_window.is_null() {
                return;
            }
            let number: isize = msg_send![ns_window, windowNumber];
            let process: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            let now: f64 = msg_send![process, systemUptime];
            // NSEventTypeLeftMouseDown = 1, NSEventTypeLeftMouseUp = 2
            for kind in [1usize, 2] {
                let event: *mut AnyObject = msg_send![
                    class!(NSEvent),
                    mouseEventWithType: kind,
                    location: objc2_core_foundation::CGPoint { x, y },
                    modifierFlags: 0usize,
                    timestamp: now,
                    windowNumber: number,
                    context: std::ptr::null::<AnyObject>(),
                    eventNumber: 0isize,
                    clickCount: 1isize,
                    pressure: 1.0f32
                ];
                let _: () = msg_send![ns_window, sendEvent: event];
            }
        }
    }

    /// Fire and forget: must not block the UI thread.
    fn screenshot(window: &Window, path: &Path) {
        #[cfg(target_os = "macos")]
        let command = {
            let bounds = window.bounds();
            let rect = format!(
                "-R{},{},{},{}",
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height)
            );
            let mut command = std::process::Command::new("screencapture");
            command.arg("-x").arg(rect).arg(path);
            command
        };
        // A Wayland client does not know where its window is, so capture the whole output.
        #[cfg(target_os = "linux")]
        let command = {
            let _ = window;
            let mut command = std::process::Command::new("grim");
            command.arg(path);
            command
        };
        let mut command = command;
        if let Err(error) = command.spawn() {
            eprintln!("screenshot: {error}");
        }
    }

    async fn sleep(cx: &AsyncWindowContext, ms: u64) {
        cx.background_executor()
            .timer(Duration::from_millis(ms))
            .await;
    }

    /// Records stats (and a screenshot) for one stage of the scripted run.
    fn stage(
        name: &str,
        shots: &Option<PathBuf>,
        this: &WeakEntity<Player>,
        cx: &mut AsyncWindowContext,
    ) {
        this.update_in(cx, |this, window, _| {
            println!("{}", this.stats(name, window));
            if let Some(dir) = shots {
                screenshot(window, &dir.join(format!("{name}.png")));
            }
        })
        .ok();
    }

    async fn script(this: WeakEntity<Player>, cx: &mut AsyncWindowContext, shots: Option<PathBuf>) {
        // Wait for playback to start (bounded).
        for _ in 0..150 {
            sleep(cx, 100).await;
            let started = this
                .update(cx, |this, _| {
                    this.mpv
                        .get("time-pos")
                        .and_then(|pos| pos.parse::<f64>().ok())
                })
                .ok()
                .flatten()
                .is_some_and(|pos| pos > 0.2);
            if started {
                break;
            }
        }
        // Where mpv covers GPUI (X11 `wid`), controls would have to come from mpv's own OSD.
        this.update(cx, |this, _| {
            if this.host.kind().starts_with("x11") {
                let text = "{\\an2\\fs40\\bord3}mpv OSD fallback    ▶ Pause    00:04 / 00:30";
                this.mpv.command(&["osd-overlay", "1", "ass-events", text]);
            }
        })
        .ok();
        sleep(cx, 4000).await;
        stage("1-windowed", &shots, &this, cx);
        sleep(cx, 400).await;

        // Pointer input: a click over the video must reach GPUI (the catcher toggles pause; the
        // NSView must not swallow it), and a click on GPUI's button must reach the button.
        #[cfg(target_os = "macos")]
        if let Ok(view) = this.update(cx, |this, _| this.host.ns_view()) {
            let pause = |this: &WeakEntity<Player>, cx: &mut AsyncWindowContext| {
                this.update(cx, |this, _| this.mpv.get("pause"))
                    .ok()
                    .flatten()
                    .unwrap_or_default()
            };
            click(&view, 480., 300.);
            sleep(cx, 500).await;
            let after_video = pause(&this, cx);
            click(&view, 50., 28.);
            sleep(cx, 500).await;
            let after_button = pause(&this, cx);
            println!(
                "{{\"stage\":\"1b-clicks\",\"pause-after-click-on-video\":\"{after_video}\",\"pause-after-click-on-button\":\"{after_button}\"}}"
            );
        }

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

        #[cfg(target_os = "macos")]
        {
            use objc2::{msg_send, runtime::AnyObject};
            this.update_in(cx, |_, window, _| window.minimize_window())
                .ok();
            sleep(cx, 2500).await;
            stage("6-minimized", &None, &this, cx);
            if let Ok(view) = this.update(cx, |this, _| this.host.ns_view()) {
                unsafe {
                    let ns_window: *mut AnyObject = msg_send![&*view, window];
                    if !ns_window.is_null() {
                        let _: () =
                            msg_send![ns_window, deminiaturize: std::ptr::null::<AnyObject>()];
                    }
                }
            }
            sleep(cx, 2500).await;
            stage("7-restored", &shots, &this, cx);
            sleep(cx, 400).await;
        }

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
            let window_background = if Host::TRANSPARENT_WINDOW {
                WindowBackgroundAppearance::Transparent
            } else {
                WindowBackgroundAppearance::Opaque
            };
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("blitfin video spike".into()),
                        ..Default::default()
                    }),
                    window_background,
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| Player::new(args, window, cx)),
            )
            .expect("opening the spike window");
            cx.activate(true);
        });
    }
}
