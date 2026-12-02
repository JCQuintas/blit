use domain::{MediaKind, QueueItem};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, Context, MouseButton, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, rgb, size,
};
use player::{
    CommandSource, Instant, LoadRequest, LocalAuthority, PlaybackCommand, PlaybackSession,
    PlayerEvent, SessionEvent, Status,
};
use player_mpv::MpvPlayer;
use std::{path::PathBuf, time::Duration};
use url::Url;

pub struct Args {
    source: Url,
    check: Option<Duration>,
    shot: Option<PathBuf>,
}

impl Args {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let (mut source, mut check, mut shot) = (None, None, None);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--check" => {
                    let seconds = args.next().and_then(|value| value.parse::<f64>().ok());
                    let seconds = seconds.filter(|seconds| seconds.is_finite() && *seconds > 0.);
                    check = Some(Duration::from_secs_f64(
                        seconds.ok_or("--check needs a number of seconds")?,
                    ));
                }
                "--shot" => {
                    shot = Some(PathBuf::from(
                        args.next().ok_or("--shot needs a file name")?,
                    ))
                }
                _ if source.is_none() => source = Some(Self::source(&arg)?),
                _ => return Err(format!("unexpected argument {arg:?}")),
            }
        }
        Ok(Self {
            source: source.ok_or("nothing to play")?,
            check,
            shot,
        })
    }

    /// An address as it is, anything else as a file.
    fn source(arg: &str) -> Result<Url, String> {
        if let Ok(url) = Url::parse(arg)
            && matches!(url.scheme(), "http" | "https" | "file")
        {
            return Ok(url);
        }
        let path = std::fs::canonicalize(arg).map_err(|error| format!("{arg}: {error}"))?;
        Url::from_file_path(&path).map_err(|()| format!("{arg}: not a usable path"))
    }
}

struct PlayerWindow {
    /// `None` when starting failed (`problem` says why) and once playback is shut down.
    session: Option<PlaybackSession>,
    source: Url,
    /// A scripted run makes no sound.
    silent: bool,
    problem: Option<String>,
    /// The view mpv draws into, and GPUI's handle for it. Declared after `session` so the
    /// player, which stops the drawing, goes first.
    #[cfg(target_os = "macos")]
    video: Option<(player_mpv::VideoView, gpui::NativeView)>,
}

impl PlayerWindow {
    fn new(args: &Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            session: None,
            source: args.source.clone(),
            silent: args.check.is_some(),
            problem: None,
            #[cfg(target_os = "macos")]
            video: None,
        };
        if let Err(problem) = this.start(window, cx) {
            this.problem = Some(problem);
        }
        if let Some(after) = args.check {
            let shot = args.shot.clone();
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(after).await;
                let passed =
                    this.update_in(cx, |this, window, _| this.check(window, shot.as_deref()));
                // Playback is shut down in `check`; nothing is left to tear down.
                std::process::exit(if passed.unwrap_or(false) { 0 } else { 1 });
            })
            .detach();
        }
        this
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        // The player speaks on its own thread; this carries what it says to the UI thread.
        let (sender, mut events) = mpsc::unbounded();
        #[cfg_attr(
            not(target_os = "macos"),
            expect(unused_mut, reason = "video output is macOS only so far")
        )]
        let mut player = MpvPlayer::new(move |event| {
            let _ = sender.unbounded_send(event);
        })
        .map_err(|error| error.to_string())?;

        #[cfg(target_os = "macos")]
        {
            use player::{Player as _, VideoSurface};
            let view = player
                .create_video_view()
                .map_err(|error| error.to_string())?;
            // SAFETY: a live `NSView` that is in no view hierarchy yet, as GPUI asks; windows
            // and their views are made on the main thread.
            let native = unsafe { gpui::NativeView::new(view.ns_view(), window, cx) }
                .map_err(|error| error.to_string())?;
            native.set_background(gpui::black(), cx);
            player
                .attach_surface(VideoSurface::AppKit)
                .map_err(|error| error.to_string())?;
            self.video = Some((view, native));
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;

        let mut session = PlaybackSession::new(Box::new(player), Box::new(LocalAuthority));
        if self.silent {
            session.dispatch(
                PlaybackCommand::SetMuted(true),
                CommandSource::LocalUi,
                Instant::now(),
            );
        }
        let item = QueueItem::new("command-line", MediaKind::Video, self.source.as_str());
        session.dispatch(
            PlaybackCommand::SetQueue {
                items: vec![item],
                start: 0,
            },
            CommandSource::LocalUi,
            Instant::now(),
        );
        self.session = Some(session);
        self.settle(cx);

        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |this, cx| this.on_player_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Ok(())
    }

    fn on_player_event(&mut self, event: PlayerEvent, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            session.handle_player_event(event, Instant::now());
        }
        self.settle(cx);
    }

    fn press(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            session.dispatch(command, CommandSource::LocalUi, Instant::now());
        }
        self.settle(cx);
    }

    /// Answers what the session asks for until it asks for nothing more.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        loop {
            let events = session.take_events();
            if events.is_empty() {
                break;
            }
            for event in events {
                match event {
                    SessionEvent::SourceNeeded { queue_id, .. } => {
                        session.provide_source(
                            queue_id,
                            LoadRequest::new(self.source.clone(), MediaKind::Video),
                        );
                    }
                    SessionEvent::PlayerError(error) => self.problem = Some(error.to_string()),
                    SessionEvent::CommandRejected { .. }
                    | SessionEvent::StateChanged
                    | SessionEvent::PositionChanged
                    | SessionEvent::QueueChanged => {}
                }
            }
        }
        cx.notify();
    }

    fn status_line(&self) -> String {
        if let Some(problem) = &self.problem {
            return problem.clone();
        }
        let Some(session) = &self.session else {
            return "stopped".to_owned();
        };
        let state = session.state();
        let what = match state.status {
            Status::Idle => "idle",
            Status::Loading => "loading",
            Status::Loaded if state.buffering => "buffering",
            Status::Loaded if state.paused => "paused",
            Status::Loaded => "playing",
        };
        let clock = |time: Duration| format!("{}:{:02}", time.as_secs() / 60, time.as_secs() % 60);
        match state.duration {
            Some(duration) => format!("{what}  {} / {}", clock(state.position), clock(duration)),
            None => format!("{what}  {}", clock(state.position)),
        }
    }

    /// The scripted run's verdict: prints what happened, takes the picture, shuts playback down.
    fn check(&mut self, window: &Window, shot: Option<&std::path::Path>) -> bool {
        let (status, position) = match &self.session {
            Some(session) => (
                format!("{:?}", session.state().status),
                session.state().position,
            ),
            None => ("no session".to_owned(), Duration::ZERO),
        };
        #[cfg(target_os = "macos")]
        let frames = self
            .video
            .as_ref()
            .map_or(0, |(view, _)| view.frames_drawn());
        #[cfg(not(target_os = "macos"))]
        let frames = 0u64;
        println!(
            "check: status={status} position={:.2}s frames={frames} problem={:?}",
            position.as_secs_f64(),
            self.problem
        );
        if let Some(shot) = shot {
            match self.screenshot(window, shot) {
                Ok(()) => println!("check: window saved to {}", shot.display()),
                Err(problem) => println!("check: no picture of the window: {problem}"),
            }
        }
        // The player first: it stops the drawing before mpv goes away.
        self.session = None;
        self.problem.is_none() && frames > 0 && position > Duration::from_secs(1)
    }

    /// Only this window, also when another one covers it.
    #[cfg(target_os = "macos")]
    fn screenshot(&self, _: &Window, to: &std::path::Path) -> Result<(), String> {
        use objc2::{msg_send, runtime::AnyObject};
        let (view, _) = self.video.as_ref().ok_or("no video view")?;
        // SAFETY: `ns_view` is a live `NSView`; `window` returns its `NSWindow` or nil, and
        // `windowNumber` an integer.
        let number: isize = unsafe {
            let view: *mut AnyObject = view.ns_view().as_ptr().cast();
            let ns_window: *mut AnyObject = msg_send![view, window];
            if ns_window.is_null() {
                return Err("the view is in no window".to_owned());
            }
            msg_send![ns_window, windowNumber]
        };
        let status = std::process::Command::new("screencapture")
            .args(["-x", "-o", "-l", &number.to_string()])
            .arg(to)
            .status()
            .map_err(|error| format!("screencapture: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("screencapture: {status}"))
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn screenshot(&self, _: &Window, _: &std::path::Path) -> Result<(), String> {
        Err("not built for this platform yet".to_owned())
    }
}

impl Render for PlayerWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_os = "macos")]
        let video = self.video.as_ref().map(|(view, native)| {
            view.set_backing_scale(f64::from(window.scale_factor()));
            div().absolute().inset_0().child(native.clone())
        });
        #[cfg(not(target_os = "macos"))]
        let video = {
            let _ = window;
            None::<gpui::Div>
        };
        div()
            .size_full()
            .relative()
            .bg(gpui::black())
            .children(video)
            // Drawn after the video and above it: the controls are GPUI's.
            .child(
                div()
                    .absolute()
                    .left_3()
                    .bottom_3()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x111827))
                    .text_color(rgb(0xf9fafb))
                    .text_sm()
                    .child(self.status_line()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.press(PlaybackCommand::TogglePause, cx)),
            )
    }
}

pub fn run(args: Args) {
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds {
            origin: point(px(80.), px(80.)),
            size: size(px(960.), px(540.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Blitfin".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        // Closing the window ends the program.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if let Err(error) = cx.open_window(options, |window, cx| {
            cx.new(|cx| PlayerWindow::new(&args, window, cx))
        }) {
            eprintln!("could not open a window: {error}");
            cx.quit();
        }
        cx.activate(true);
    });
}
